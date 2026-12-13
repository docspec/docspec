//! Streaming oxa.dev JSON reader for `DocSpec`.
//!
//! **Experimental prototype.** [`OxaReader`] turns an [oxa.dev](https://oxa.dev/)
//! JSON document into a `DocSpec` event stream without building a tree.
//!
//! # Key order
//!
//! JSON objects have no key order, but a start event needs a node's `type`
//! (and scalars such as `level`) before its payload (`children` or `value`)
//! arrives. The reader therefore reads the input twice:
//!
//! 1. A first pass records a small header (type and scalars) for each node
//!    whose header keys come after its payload, keyed by the node's position in
//!    document order.
//! 2. The input is rewound, and the second pass streams events. A node whose
//!    header was recorded takes it from the front of that list.
//!
//! Input that writes `type` first, as [`docspec-oxa-writer`] does, records
//! nothing, so memory stays constant. Input with sorted keys records one header
//! per container node, bounded by [`MAX_DEFERRED_HEADERS`].
//!
//! [`docspec-oxa-writer`]: https://docs.rs/docspec-oxa-writer
//!
//! # Supported nodes
//!
//! - `Document` (root only), `Paragraph`, `Heading`, `ThematicBreak` and `Text`.
//! - `Strong`, `Emphasis`, `Subscript` and `Superscript`, as text styles.
//!
//! Nodes of any other type are dropped together with their children. Keys the
//! reader does not know are skipped.
//!
//! # Example
//!
//! ```
//! use std::io::Cursor;
//!
//! use docspec_core::{Event, EventSource};
//! use docspec_oxa_reader::OxaReader;
//!
//! let json = r#"{"type":"Document","children":[{"children":[{"type":"Text","value":"Hi"}],"type":"Paragraph"}]}"#;
//! let mut reader = OxaReader::from_reader(Cursor::new(json))?;
//! let mut events = Vec::new();
//! while let Some(event) = reader.next_event()? {
//!     events.push(event);
//! }
//! assert_eq!(events.len(), 5);
//! # Ok::<(), docspec_core::Error>(())
//! ```

use std::io::{Read, Seek, SeekFrom};

use docspec_core::{Error, Event, EventSource, Result, TextStyleKind};
use struson::reader::{JsonReader, JsonStreamReader, ReaderError, ValueType};

mod actson_tokens;
mod jep_tokens;
mod scanner;
mod serde_index;
mod tokens;

/// Which JSON parser runs the first pass.
///
/// All record the same headers; they differ in speed and in the wording of
/// JSON syntax errors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum FirstPass {
    /// struson's pull reader.
    #[default]
    Struson,
    /// `serde_json`, with visitors that only look at node keys.
    Serde,
    /// json-event-parser's pull reader.
    JsonEventParser,
    /// actson's push parser, fed from a buffered reader.
    Actson,
    /// A hand-written scanner that only follows structure and keys.
    ///
    /// It does not validate the JSON: malformed input is reported by the
    /// second pass instead, after some events have been emitted.
    Scanner,
}

/// Which JSON parser runs the second pass, the one that emits events.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum SecondPass {
    /// struson's pull reader.
    #[default]
    Struson,
    /// json-event-parser's pull reader.
    JsonEventParser,
    /// actson's push parser, fed from a buffered reader.
    Actson,
}

/// The most headers the first pass records before it rejects the input.
///
/// Each header takes about 16 bytes, so this bounds the list to roughly 16 MB.
/// JSON nesting itself is bounded by struson's default depth limit of 128.
pub const MAX_DEFERRED_HEADERS: usize = 1_000_000;

/// The oxa.dev node types this reader understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeKind {
    Document,
    Paragraph,
    Heading,
    ThematicBreak,
    Text,
    Strong,
    Emphasis,
    Subscript,
    Superscript,
    Unknown,
}

impl NodeKind {
    fn parse(name: &str) -> Self {
        match name {
            "Document" => Self::Document,
            "Paragraph" => Self::Paragraph,
            "Heading" => Self::Heading,
            "ThematicBreak" => Self::ThematicBreak,
            "Text" => Self::Text,
            "Strong" => Self::Strong,
            "Emphasis" => Self::Emphasis,
            "Subscript" => Self::Subscript,
            "Superscript" => Self::Superscript,
            _ => Self::Unknown,
        }
    }

    fn style(self) -> Option<TextStyleKind> {
        match self {
            Self::Strong => Some(TextStyleKind::Bold),
            Self::Emphasis => Some(TextStyleKind::Italic),
            Self::Subscript => Some(TextStyleKind::Subscript),
            Self::Superscript => Some(TextStyleKind::Superscript),
            _ => None,
        }
    }
}

/// The keys of a node object the reader acts on.
#[derive(Clone, Copy)]
enum Key {
    Type,
    Level,
    Children,
    Value,
    Other,
}

impl Key {
    fn parse(name: &str) -> Self {
        match name {
            "type" => Self::Type,
            "level" => Self::Level,
            "children" => Self::Children,
            "value" => Self::Value,
            _ => Self::Other,
        }
    }
}

/// What a start event needs to know about a node.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Header {
    kind: Option<NodeKind>,
    level: Option<u8>,
}

impl Header {
    /// Reads the value of a `type` key, or else a `level` key, into the header.
    fn read<J>(&mut self, key: Key, json: &mut J) -> Result<()>
    where
        J: JsonReader,
    {
        if matches!(key, Key::Type) {
            self.kind = Some(NodeKind::parse(json.next_str().json()?));
            return Ok(());
        }
        self.level = Some(parse_level(json.next_number_as_str().json()?)?);
        Ok(())
    }

    fn kind(self) -> Result<NodeKind> {
        self.kind
            .ok_or_else(|| parse_err("node without a \"type\"".to_owned()))
    }
}

/// Parses a heading level, which must be 1–9.
fn parse_level(raw: &str) -> Result<u8> {
    raw.parse::<u8>()
        .ok()
        .filter(|level| (1..=9).contains(level))
        .ok_or_else(|| parse_err(format!("heading level must be 1-9, found {raw}")))
}

/// A header recorded by the first pass, for the node at `ordinal` in document order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Deferred {
    ordinal: u64,
    header: Header,
}

/// An open node during the first pass.
struct IndexFrame {
    ordinal: u64,
    header: Header,
    payload_seen: bool,
    late: bool,
    in_children: bool,
}

/// First pass: records the header of every node whose header keys follow its payload.
///
/// Also checks the whole input is well-formed JSON and every node has a type.
fn index<R>(input: R, max_deferred: usize) -> Result<Vec<Deferred>>
where
    R: Read,
{
    let mut json = JsonStreamReader::new(input);
    let mut deferred = Vec::new();
    let mut ordinal = 0u64;
    let mut stack = vec![open_index_frame(&mut json, &mut ordinal)?];
    while let Some(frame) = stack.last_mut() {
        if frame.in_children {
            if !json.has_next().json()? {
                json.end_array().json()?;
                frame.in_children = false;
            } else if json.peek().json()? == ValueType::Object {
                let child = open_index_frame(&mut json, &mut ordinal)?;
                stack.push(child);
            } else {
                json.skip_value().json()?;
            }
            continue;
        }
        if json.has_next().json()? {
            match Key::parse(json.next_name().json()?) {
                key @ (Key::Type | Key::Level) => {
                    frame.header.read(key, &mut json)?;
                    frame.late |= frame.payload_seen;
                }
                Key::Children => {
                    frame.payload_seen = true;
                    json.begin_array().json()?;
                    frame.in_children = true;
                }
                Key::Value => {
                    frame.payload_seen = true;
                    json.skip_value().json()?;
                }
                Key::Other => json.skip_value().json()?,
            }
            continue;
        }
        json.end_object().json()?;
        frame.header.kind()?;
        if frame.late {
            if deferred.len() >= max_deferred {
                return Err(parse_err(format!(
                    "more than {max_deferred} nodes have their \"type\" after their content"
                )));
            }
            deferred.push(Deferred {
                ordinal: frame.ordinal,
                header: frame.header,
            });
        }
        stack.pop();
    }
    json.consume_trailing_whitespace().json()?;
    // Nodes close child-first; the second pass meets them parent-first.
    deferred.sort_unstable_by_key(|entry| entry.ordinal);
    Ok(deferred)
}

fn open_index_frame<J>(json: &mut J, ordinal: &mut u64) -> Result<IndexFrame>
where
    J: JsonReader,
{
    json.begin_object().json()?;
    let frame = IndexFrame {
        ordinal: *ordinal,
        header: Header::default(),
        payload_seen: false,
        late: false,
        in_children: false,
    };
    *ordinal = ordinal.saturating_add(1);
    Ok(frame)
}

/// An open node during the second pass.
struct Frame {
    header: Header,
    started: bool,
    /// Whether this node's events are emitted (false inside a dropped node).
    emit: bool,
    in_children: bool,
}

impl Frame {
    /// Opens a node: takes its recorded header, if any, and inherits whether it emits.
    fn open(queue: &mut Queue, parent_emits: bool) -> Self {
        Self {
            header: queue.next_header(),
            started: false,
            emit: parent_emits,
            in_children: false,
        }
    }
}

/// The headers recorded by the first pass, consumed by the second in document order.
struct Queue {
    deferred: Vec<Deferred>,
    next: usize,
    ordinal: u64,
}

impl Queue {
    const fn new(deferred: Vec<Deferred>) -> Self {
        Self {
            deferred,
            next: 0,
            ordinal: 0,
        }
    }

    /// Counts one more node and returns its recorded header, or an empty one.
    fn next_header(&mut self) -> Header {
        let ordinal = self.ordinal;
        self.ordinal = self.ordinal.saturating_add(1);
        let recorded = self
            .deferred
            .get(self.next)
            .filter(|entry| entry.ordinal == ordinal)
            .map(|entry| entry.header);
        if recorded.is_some() {
            self.next = self.next.saturating_add(1);
        }
        recorded.unwrap_or_default()
    }
}

/// The second pass on struson.
struct StrusonPass2 {
    json: JsonStreamReader<Box<dyn Read + Send>>,
    queue: Queue,
    stack: Vec<Frame>,
    begun: bool,
}

impl StrusonPass2 {
    /// Opens the node object at the reader's position.
    fn open(&mut self) -> Result<()> {
        self.json.begin_object().json()?;
        let parent_emits = self.stack.last().is_none_or(|parent| parent.emit);
        let frame = Frame::open(&mut self.queue, parent_emits);
        self.stack.push(frame);
        Ok(())
    }
}

impl EventSource for StrusonPass2 {
    fn next_event(&mut self) -> Result<Option<Event>> {
        if !self.begun {
            self.begun = true;
            self.open()?;
        }
        // Each turn advances one JSON step; most steps produce no event.
        loop {
            let root = self.stack.len() == 1;
            let Some(frame) = self.stack.last_mut() else {
                return Ok(None);
            };
            if frame.in_children {
                if !self.json.has_next().json()? {
                    self.json.end_array().json()?;
                    frame.in_children = false;
                } else if self.json.peek().json()? == ValueType::Object {
                    self.open()?;
                } else {
                    self.json.skip_value().json()?;
                }
                continue;
            }
            if !self.json.has_next().json()? {
                // A node without payload starts here, and ends on the next turn.
                if !frame.started {
                    match start(frame, root)? {
                        Some(event) => return Ok(Some(event)),
                        None => continue,
                    }
                }
                self.json.end_object().json()?;
                let event = end(frame)?;
                self.stack.pop();
                match event {
                    Some(event) => return Ok(Some(event)),
                    None => continue,
                }
            }
            let event = match Key::parse(self.json.next_name().json()?) {
                key @ (Key::Type | Key::Level) => {
                    // Re-reading a recorded header yields the same values.
                    frame.header.read(key, &mut self.json)?;
                    None
                }
                Key::Children => {
                    let event = start(frame, root)?;
                    self.json.begin_array().json()?;
                    frame.in_children = true;
                    event
                }
                Key::Value => {
                    let event = start(frame, root)?;
                    if frame.emit && frame.header.kind == Some(NodeKind::Text) {
                        let content = self.json.next_string().json()?;
                        Some(Event::Text { content })
                    } else {
                        self.json.skip_value().json()?;
                        event
                    }
                }
                Key::Other => {
                    self.json.skip_value().json()?;
                    None
                }
            };
            if event.is_some() {
                return Ok(event);
            }
        }
    }
}

/// The second pass, on the parser [`SecondPass`] chose.
enum Pass2 {
    Struson(StrusonPass2),
    JsonEventParser(tokens::TokenPass2<jep_tokens::JepTokens<Box<dyn Read + Send>>>),
    Actson(tokens::TokenPass2<actson_tokens::ActsonTokens<Box<dyn Read + Send>>>),
}

/// A streaming oxa.dev JSON reader that implements [`EventSource`].
///
/// See the [crate documentation](crate) for how it handles key order.
pub struct OxaReader {
    pass2: Pass2,
}

impl core::fmt::Debug for OxaReader {
    #[inline]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let (queue, depth) = match &self.pass2 {
            Pass2::Struson(pass) => (&pass.queue, pass.stack.len()),
            Pass2::JsonEventParser(pass) => (pass.queue(), pass.depth()),
            Pass2::Actson(pass) => (pass.queue(), pass.depth()),
        };
        f.debug_struct("OxaReader")
            .field("deferred", &queue.deferred.len())
            .field("depth", &depth)
            .finish_non_exhaustive()
    }
}

impl OxaReader {
    /// Creates a reader over seekable oxa.dev JSON input.
    ///
    /// Runs the first pass immediately, then rewinds the input to the start.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not well-formed JSON, a node has no
    /// `type`, a `level` is outside 1–9, more than [`MAX_DEFERRED_HEADERS`]
    /// nodes have their type after their content, or the input cannot be read
    /// or rewound.
    #[inline]
    pub fn from_reader<R>(reader: R) -> Result<Self>
    where
        R: Read + Seek + Send + 'static,
    {
        Self::with_passes(reader, FirstPass::default(), SecondPass::default())
    }

    /// Creates a reader like [`OxaReader::from_reader`], with the given first-pass parser.
    ///
    /// # Errors
    ///
    /// The same as [`OxaReader::from_reader`].
    #[inline]
    pub fn with_first_pass<R>(reader: R, first_pass: FirstPass) -> Result<Self>
    where
        R: Read + Seek + Send + 'static,
    {
        Self::with_passes(reader, first_pass, SecondPass::default())
    }

    /// Creates a reader like [`OxaReader::from_reader`], with the given parser for each pass.
    ///
    /// # Errors
    ///
    /// The same as [`OxaReader::from_reader`]. With [`FirstPass::Scanner`],
    /// malformed JSON is reported by [`EventSource::next_event`] instead.
    #[inline]
    pub fn with_passes<R>(reader: R, first_pass: FirstPass, second_pass: SecondPass) -> Result<Self>
    where
        R: Read + Seek + Send + 'static,
    {
        Self::with_limit(reader, first_pass, second_pass, MAX_DEFERRED_HEADERS)
    }

    fn with_limit<R>(
        mut reader: R,
        first_pass: FirstPass,
        second_pass: SecondPass,
        max_deferred: usize,
    ) -> Result<Self>
    where
        R: Read + Seek + Send + 'static,
    {
        let deferred = match first_pass {
            FirstPass::Struson => index(&mut reader, max_deferred)?,
            FirstPass::Serde => serde_index::index(&mut reader, max_deferred)?,
            FirstPass::JsonEventParser => {
                tokens::index(jep_tokens::JepTokens::new(&mut reader), max_deferred)?
            }
            FirstPass::Actson => {
                tokens::index(actson_tokens::ActsonTokens::new(&mut reader), max_deferred)?
            }
            FirstPass::Scanner => tokens::index(scanner::Scanner::new(&mut reader), max_deferred)?,
        };
        reader.seek(SeekFrom::Start(0))?;
        let boxed: Box<dyn Read + Send> = Box::new(reader);
        let queue = Queue::new(deferred);
        let pass2 = match second_pass {
            SecondPass::Struson => Pass2::Struson(StrusonPass2 {
                json: JsonStreamReader::new(boxed),
                queue,
                stack: Vec::new(),
                begun: false,
            }),
            SecondPass::JsonEventParser => Pass2::JsonEventParser(tokens::TokenPass2::new(
                jep_tokens::JepTokens::new(boxed),
                queue,
            )),
            SecondPass::Actson => Pass2::Actson(tokens::TokenPass2::new(
                actson_tokens::ActsonTokens::new(boxed),
                queue,
            )),
        };
        Ok(Self { pass2 })
    }
}

/// Marks a node as started and returns its start event, if any.
fn start(frame: &mut Frame, root: bool) -> Result<Option<Event>> {
    if frame.started {
        return Ok(None);
    }
    frame.started = true;
    let kind = frame.header.kind()?;
    if root && kind != NodeKind::Document {
        return Err(parse_err(format!(
            "the root node must be a Document, found {kind:?}"
        )));
    }
    frame.emit &= kind != NodeKind::Unknown && (root || kind != NodeKind::Document);
    if !frame.emit {
        return Ok(None);
    }
    Ok(match kind {
        NodeKind::Document => Some(Event::StartDocument {
            id: None,
            language: None,
            metadata: None,
        }),
        NodeKind::Paragraph => Some(Event::StartParagraph {
            alignment: None,
            id: None,
        }),
        NodeKind::Heading => Some(Event::StartHeading {
            id: None,
            level: frame
                .header
                .level
                .ok_or_else(|| parse_err("Heading without a \"level\"".to_owned()))?,
        }),
        NodeKind::ThematicBreak => Some(Event::ThematicBreak { id: None }),
        other => other.style().map(|style| Event::StartTextStyle {
            kind: style,
            id: None,
        }),
    })
}

/// Returns the end event of a started node, if any.
fn end(frame: &Frame) -> Result<Option<Event>> {
    if !frame.emit {
        return Ok(None);
    }
    Ok(match frame.header.kind()? {
        NodeKind::Document => Some(Event::EndDocument),
        NodeKind::Paragraph => Some(Event::EndParagraph),
        NodeKind::Heading => Some(Event::EndHeading),
        other => other.style().map(|_| Event::EndTextStyle),
    })
}

impl EventSource for OxaReader {
    #[inline]
    fn next_event(&mut self) -> Result<Option<Event>> {
        match &mut self.pass2 {
            Pass2::Struson(pass) => pass.next_event(),
            Pass2::JsonEventParser(pass) => pass.next_event(),
            Pass2::Actson(pass) => pass.next_event(),
        }
    }
}

/// Converts struson's errors into `DocSpec` JSON errors.
trait JsonResult<T> {
    fn json(self) -> Result<T>;
}

impl<T> JsonResult<T> for core::result::Result<T, ReaderError> {
    fn json(self) -> Result<T> {
        self.map_err(|err| Error::Json {
            message: err.to_string(),
            position: None,
        })
    }
}

const fn parse_err(message: String) -> Error {
    Error::Parse {
        message,
        position: None,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    /// Runs every first pass, checks they agree, and returns what they recorded.
    fn deferred(json: &str) -> Vec<Deferred> {
        let max = MAX_DEFERRED_HEADERS;
        let struson = index(Cursor::new(json), max).unwrap_or_default();
        let others = [
            serde_index::index(Cursor::new(json), max),
            tokens::index(jep_tokens::JepTokens::new(Cursor::new(json)), max),
            tokens::index(actson_tokens::ActsonTokens::new(Cursor::new(json)), max),
            tokens::index(scanner::Scanner::new(Cursor::new(json)), max),
        ];
        for other in others {
            assert_eq!(other.unwrap_or_default(), struson);
        }
        struson
    }

    #[test]
    fn type_first_input_records_nothing() {
        let json = r#"{"type":"Document","children":[{"type":"Heading","level":2,"children":[{"type":"Text","value":"a"}]}]}"#;
        assert_eq!(deferred(json), Vec::new());
    }

    #[test]
    fn sorted_input_records_each_container() {
        let json = r#"{"children":[{"children":[{"type":"Text","value":"a"}],"level":2,"type":"Heading"}],"type":"Document"}"#;
        let heading = Header {
            kind: Some(NodeKind::Heading),
            level: Some(2),
        };
        let document = Header {
            kind: Some(NodeKind::Document),
            level: None,
        };
        assert_eq!(
            deferred(json),
            vec![
                Deferred {
                    ordinal: 0,
                    header: document,
                },
                Deferred {
                    ordinal: 1,
                    header: heading,
                },
            ]
        );
    }

    #[test]
    fn deferred_header_limit_is_enforced() {
        let json = r#"{"children":[{"children":[],"type":"Paragraph"}],"type":"Document"}"#;
        for first_pass in [
            FirstPass::Struson,
            FirstPass::Serde,
            FirstPass::JsonEventParser,
            FirstPass::Actson,
            FirstPass::Scanner,
        ] {
            let err = OxaReader::with_limit(Cursor::new(json), first_pass, SecondPass::Struson, 1)
                .map(|_| ());
            assert_eq!(
                err.map_err(|e| e.to_string()),
                Err(
                    "parse error: more than 1 nodes have their \"type\" after their content"
                        .to_owned()
                )
            );
        }
    }
}

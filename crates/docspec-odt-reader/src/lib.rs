#![forbid(unsafe_code)]
//! ODT to `DocSpec` event stream reader.
//!
//! [`OdtReader`] implements [`EventSource`] for ODT files. It
//! reads `content.xml` from the ODT (ZIP) archive with `quick-xml` and emits
//! one event per XML token, so nothing is queued or buffered.
//!
//! # Scope
//!
//! Only paragraphs, headings, links, and lists are read for now.
//!
//! **In scope**: paragraphs (`<text:p>`), headings (`<text:h>`, with the level
//! from `text:outline-level`: 1 when absent, read as 9 when above 9, and a
//! parse error when it is not a number from 1 to 255), their text, spans
//! (`<text:span>` — transparent, their text is emitted unstyled), links
//! (`<text:a>`, with the target from `xlink:href` and the title from
//! `office:title`; one without a target, or inside another link, is
//! transparent), repeated spaces (`<text:s>`), tabs (`<text:tab>`, emitted as
//! a `Text` event whose content is `"\t"`), line breaks
//! (`<text:line-break>`), list items (`<text:list-item>`, nested by
//! `<text:list>`; the paragraphs and headings inside stay inside the item),
//! and every other text-namespace element inside a paragraph or heading
//! (fields such as `<text:date>` or `<text:sequence>`, `<text:meta>`, ruby,
//! hidden text — transparent like spans, so their displayed text is kept;
//! matched by namespace, whatever the prefix).
//! Emits: `StartDocument`, `StartParagraph`, `StartHeading`,
//! `StartUnorderedListItem`, `StartLink`, `Text`, `LineBreak`, `EndLink`,
//! `EndParagraph`, `EndHeading`, `EndUnorderedListItem`, `EndDocument`.
//!
//! Every list item is read as a bullet (`ListStyleType::Disc`); numbered
//! lists come out as bullets too. List headers (`<text:list-header>`) are not
//! items: their paragraphs come out as if outside it. Paragraphs and headings
//! inside table cells and sections come out flat, as if they were at the top
//! level.
//!
//! **Out of scope (silently dropped)**:
//! - Notes (`<text:note>`) and elements of other namespaces inside a paragraph
//!   or heading, with their subtree: frames, images, and annotations
//! - Paragraphs styled to look like headings (a `<text:p>` with a heading
//!   style) — emitted as paragraphs
//! - Tracked changes (`<text:tracked-changes>`) — accept-changes semantics
//! - Styles, alignment, link target frames, list numbering and start
//!   values, and document metadata
//! - Flat ODT (`.fodt`) and encrypted documents
//!
//! Whitespace is emitted as written; ODF whitespace collapsing is not applied.
//!
//! # Streaming Guarantee
//!
//! - **`from_path`**: streams `content.xml`; memory is proportional to the
//!   largest single XML node (one long text run, say), not to the file.
//! - **`from_reader`**: buffers `content.xml` into memory — O(N) in document
//!   size. Use `from_path` for large documents.
//!
//! Neither the decompressed `content.xml` size nor a single node is capped yet
//! (#582), so a crafted file can exhaust memory.
//!
//! # Quick Start
//!
//! ```no_run
//! use docspec_odt_reader::{EventSource, OdtReader};
//!
//! let mut reader = OdtReader::from_path("document.odt")?;
//! while let Some(event) = reader.next_event()? {
//!     println!("{event:?}");
//! }
//! # Ok::<(), docspec_core::Error>(())
//! ```

use core::fmt::Display;
use core::num::NonZeroU8;
use core::str::FromStr;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::Path;

pub use docspec_core::EventSource;
use docspec_core::{Error, Event, ListStyleType, Result};
use docspec_zip::{open_archive, read_optional_entry, StreamingArchive};
use quick_xml::events::{BytesEnd, BytesStart, Event as XmlEvent};
use quick_xml::name::{Namespace, ResolveResult};
use quick_xml::NsReader;

/// The archive entry holding the document body.
const CONTENT_ENTRY: &str = "content.xml";

/// The ODF text namespace, which holds the paragraph-level elements.
const TEXT_NS: &[u8] = b"urn:oasis:names:tc:opendocument:xmlns:text:1.0";

/// Starts every error about malformed `content.xml` content.
const CONTEXT: &str = "malformed content.xml";

/// The highest heading level the event model allows; higher ones are clamped.
const MAX_HEADING_LEVEL: u8 = 9;

// Element names, matched by local name so any namespace prefix works.
const A: &[u8] = b"a";
const H: &[u8] = b"h";
const LINE_BREAK: &[u8] = b"line-break";
const NOTE: &[u8] = b"note";
const LIST: &[u8] = b"list";
const LIST_ITEM: &[u8] = b"list-item";
const P: &[u8] = b"p";
const S: &[u8] = b"s";
const SPAN: &[u8] = b"span";
const TAB: &[u8] = b"tab";
const TRACKED_CHANGES: &[u8] = b"tracked-changes";

/// Which part of the stream comes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// `StartDocument` is next.
    NotStarted,
    /// `content.xml` is being read.
    Body,
    /// The stream is exhausted.
    Finished,
}

/// The block whose inline content is being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    /// Inside `<text:p>`.
    Paragraph,
    /// Inside `<text:h>`.
    Heading,
}

/// A streaming ODT reader that implements [`EventSource`].
///
/// See the crate-level docs for the elements it recognizes.
///
/// # Errors
///
/// Returns [`Error::Io`] for I/O failures and [`Error::Parse`] for malformed
/// archives or XML.
pub struct OdtReader {
    xml: NsReader<BufReader<Box<dyn Read>>>,
    scratch: Vec<u8>,
    phase: Phase,
    /// The open paragraph or heading, if any. Blocks never nest.
    block: Option<Block>,
    /// The open link, if any, holding how many `<text:a>` are open inside it.
    /// Links never nest, so those inner anchors are transparent.
    link: Option<usize>,
    /// `<text:list>` elements open; an item's level is this minus one.
    list_depth: u32,
    /// List items emitted and not yet closed.
    open_items: u32,
    /// Nesting depth inside a subtree that is being dropped; 0 when not skipping.
    skip_depth: usize,
    /// Elements opened and not yet closed; nonzero at EOF means a cut-off file.
    open_elements: usize,
    /// Whether a root element was seen; an empty or text-only file has none.
    saw_root: bool,
}

impl core::fmt::Debug for OdtReader {
    #[inline]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("OdtReader")
            .field("phase", &self.phase)
            .finish_non_exhaustive()
    }
}

impl OdtReader {
    /// Creates a reader from any `Read + Seek` source holding an ODT archive.
    ///
    /// **Memory note**: this buffers `content.xml` into memory. Use
    /// [`from_path`](Self::from_path) to stream it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Parse`] if the input is not a valid ZIP archive or has
    /// no `content.xml`, and [`Error::Io`] for I/O failures.
    #[inline]
    pub fn from_reader<R>(reader: R) -> Result<Self>
    where
        R: Read + Seek + 'static,
    {
        let mut archive = open_archive(reader)?;
        let content = read_optional_entry(&mut archive, CONTENT_ENTRY)?
            .ok_or_else(|| malformed("entry is missing"))?;
        Ok(Self::new(Box::new(Cursor::new(content))))
    }

    /// Creates a reader for the ODT file at `path`, streaming `content.xml`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Io`] if the file cannot be opened or `path` is a
    /// directory, and [`Error::Parse`] if it is not a valid ZIP archive or has
    /// no `content.xml`.
    #[inline]
    pub fn from_path<P>(path: P) -> Result<Self>
    where
        P: AsRef<Path>,
    {
        let path = path.as_ref();
        if path.is_dir() {
            return Err(Error::Io {
                source: std::io::ErrorKind::IsADirectory.into(),
            });
        }
        Ok(Self::new(Box::new(StreamingArchive::open(
            path,
            CONTENT_ENTRY,
        )?)))
    }

    fn new(content: Box<dyn Read>) -> Self {
        let mut xml = NsReader::from_reader(BufReader::new(content));
        let config = xml.config_mut();
        // The reader tracks element scope itself: a stray close tag is tolerated only when it
        // leaves no block or list item open.
        config.check_end_names = false;
        // `<text:p/>` then arrives as a start and an end, like `<text:p></text:p>`.
        config.expand_empty_elements = true;
        Self {
            xml,
            scratch: Vec::new(),
            phase: Phase::NotStarted,
            block: None,
            link: None,
            list_depth: 0,
            open_items: 0,
            skip_depth: 0,
            open_elements: 0,
            saw_root: false,
        }
    }
}

impl EventSource for OdtReader {
    #[inline]
    fn next_event(&mut self) -> Result<Option<Event>> {
        match self.phase {
            Phase::NotStarted => {
                self.phase = Phase::Body;
                return Ok(Some(Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                }));
            }
            Phase::Finished => return Ok(None),
            Phase::Body => {}
        }
        // Taken out so the tokens borrowing it leave `self` free for the element handlers.
        let mut scratch = core::mem::take(&mut self.scratch);
        let event = self.read_body(&mut scratch);
        self.scratch = scratch;
        event
    }
}

impl OdtReader {
    /// The next event from `content.xml`, reading tokens into `scratch`.
    fn read_body(&mut self, scratch: &mut Vec<u8>) -> Result<Option<Event>> {
        loop {
            scratch.clear();
            let token = self
                .xml
                .read_event_into(scratch)
                .map_err(|err| docspec_xml::xml_error(CONTEXT, err))?;
            match token {
                XmlEvent::Start(_) => {
                    self.open_elements = self.open_elements.saturating_add(1);
                    self.saw_root = true;
                }
                XmlEvent::End(_) => self.open_elements = self.open_elements.saturating_sub(1),
                _ => {}
            }
            let event = match token {
                XmlEvent::Eof => {
                    if self.open_elements > 0
                        || self.open_items > 0
                        || self.block.is_some()
                        || !self.saw_root
                    {
                        return Err(malformed("unexpected end of file"));
                    }
                    self.phase = Phase::Finished;
                    Some(Event::EndDocument)
                }
                XmlEvent::Start(_) if self.skip_depth > 0 => {
                    self.skip_depth = self.skip_depth.saturating_add(1);
                    None
                }
                XmlEvent::End(_) if self.skip_depth > 0 => {
                    self.skip_depth = self.skip_depth.saturating_sub(1);
                    None
                }
                _ if self.skip_depth > 0 => None,
                XmlEvent::Start(start) => self.start_element(&start)?,
                XmlEvent::End(end) => self.end_element(&end)?,
                // shortcut: ODF whitespace collapsing is not applied, upgrade when a real
                // file shows doubled spaces.
                XmlEvent::Text(raw) if self.block.is_some() => {
                    text(raw.decode().map_err(malformed)?.into_owned())
                }
                XmlEvent::CData(raw) if self.block.is_some() => {
                    text(raw.decode().map_err(malformed)?.into_owned())
                }
                XmlEvent::GeneralRef(reference) if self.block.is_some() => {
                    text(docspec_xml::resolve_reference(CONTEXT, &reference)?)
                }
                _ => None,
            };
            if event.is_some() {
                return Ok(event);
            }
        }
    }

    /// The event for an element that closes outside a dropped subtree, if any.
    fn end_element(&mut self, end: &BytesEnd<'_>) -> Result<Option<Event>> {
        Ok(match (self.block, end.local_name().as_ref()) {
            (Some(_), A) if self.link == Some(0) => {
                self.link = None;
                Some(Event::EndLink)
            }
            (Some(_), A) if self.link.is_some() => {
                self.link = self.link.map(|inner| inner.saturating_sub(1));
                None
            }
            (Some(_), P | H) if self.link.is_some() => {
                return Err(malformed("link not closed before its block ends"));
            }
            (Some(Block::Paragraph), P) => {
                self.block = None;
                Some(Event::EndParagraph)
            }
            (Some(Block::Heading), H) => {
                self.block = None;
                Some(Event::EndHeading)
            }
            (Some(_), P | H) => {
                return Err(malformed("block closed by a mismatched tag"));
            }
            (Some(_), LIST_ITEM) => {
                return Err(malformed("list item closed before its block ends"));
            }
            (None, LIST) => {
                self.list_depth = self.list_depth.saturating_sub(1);
                None
            }
            (None, LIST_ITEM) if self.open_items > 0 => {
                self.open_items = self.open_items.saturating_sub(1);
                Some(Event::EndUnorderedListItem)
            }
            _ => None,
        })
    }

    /// Whether `start` is bound to the ODF text namespace, whatever its prefix.
    fn in_text_namespace(&self, start: &BytesStart<'_>) -> bool {
        matches!(
            self.xml.resolver().resolve_element(start.name()).0,
            ResolveResult::Bound(Namespace(TEXT_NS))
        )
    }

    /// The event for an element that opens outside a dropped subtree, if any.
    fn start_element(&mut self, start: &BytesStart<'_>) -> Result<Option<Event>> {
        Ok(match (self.block.is_some(), start.local_name().as_ref()) {
            (false, P) => {
                self.block = Some(Block::Paragraph);
                Some(Event::StartParagraph {
                    alignment: None,
                    id: None,
                })
            }
            (false, H) => {
                // Absent means level 1; zero is not a level.
                let level = number::<NonZeroU8>(&self.xml, start, "outline-level")?
                    .map_or(1, |level| level.get().min(MAX_HEADING_LEVEL));
                self.block = Some(Block::Heading);
                Some(Event::StartHeading { id: None, level })
            }
            (false, LIST) => {
                self.list_depth = self.list_depth.saturating_add(1);
                None
            }
            // shortcut: every list is read as bullets, upgrade by resolving its list style.
            (false, LIST_ITEM) => {
                self.open_items = self.open_items.saturating_add(1);
                Some(Event::StartUnorderedListItem {
                    id: None,
                    level: self.list_depth.saturating_sub(1),
                    style_type: ListStyleType::Disc,
                })
            }
            (false, TRACKED_CHANGES) => {
                self.skip_depth = 1;
                None
            }
            (true, A) if self.link.is_some() => {
                self.link = self.link.map(|inner| inner.saturating_add(1));
                None
            }
            (true, A) => {
                let attr = |name| docspec_xml::attr_string(&self.xml, start, name, CONTEXT);
                // `xlink:href` is required by ODF; without it the element stays transparent.
                let href = attr(b"href")?;
                let title = attr(b"title")?;
                href.map(|href| {
                    self.link = Some(0);
                    Event::StartLink {
                        href,
                        id: None,
                        title,
                    }
                })
            }
            (false, _) | (true, SPAN) => None,
            (true, S) => {
                // `u16` bounds the allocation a hostile count could force.
                let count = number::<u16>(&self.xml, start, "c")?.map_or(1, usize::from);
                text(" ".repeat(count))
            }
            (true, TAB) => text("\t".to_string()),
            (true, LINE_BREAK) => Some(Event::LineBreak),
            // Fields, metadata, ruby, and the like: keep their text, like spans.
            (true, name)
                if !matches!(name, P | H | LIST | LIST_ITEM | NOTE)
                    && self.in_text_namespace(start) =>
            {
                None
            }
            // Notes, nested blocks, frames, and annotations hold paragraphs of their own,
            // which must not nest; other non-text elements are dropped with them.
            (true, _) => {
                self.skip_depth = 1;
                None
            }
        })
    }
}

/// A `Text` event for `content`, or nothing when it is empty.
fn text(content: String) -> Option<Event> {
    (!content.is_empty()).then_some(Event::Text { content })
}

/// The numeric value of the text-namespace attribute `name`, or `None` when it
/// is absent. Matched by local name, like elements, so any prefix works.
fn number<T>(
    xml: &quick_xml::Reader<impl Read>,
    start: &BytesStart<'_>,
    name: &str,
) -> Result<Option<T>>
where
    T: FromStr,
{
    docspec_xml::attr_string(xml, start, name.as_bytes(), CONTEXT)?
        .map(|value| {
            value
                .parse()
                .ok()
                .ok_or_else(|| malformed(format!("invalid text:{name}")))
        })
        .transpose()
}

/// Builds a position-less parse error for `content.xml`.
fn malformed<E>(err: E) -> Error
where
    E: Display,
{
    docspec_xml::malformed(CONTEXT, err)
}

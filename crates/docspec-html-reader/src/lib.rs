//! HTML to `DocSpec` event stream reader.
//!
//! This crate provides an [`HtmlReader`] that implements [`EventSource`] to convert
//! HTML documents into the `DocSpec` event stream format. It uses `html5gum`
//! to parse HTML5-compliant markup and emits typed events representing document
//! structure.
//!
//! # Quick Start
//!
//! ```
//! use docspec_html_reader::{HtmlReader, EventSource};
//!
//! let html = "<p>Hello world</p>";
//! let mut reader = HtmlReader::from_str(html);
//!
//! while let Some(event) = reader.next_event()? {
//!     println!("{event:?}");
//! }
//! # Ok::<(), docspec_core::Error>(())
//! ```
//!
//! # Supported Elements
//!
//! - Paragraphs → `StartParagraph` / `EndParagraph`
//!
//! # Custom Elements
//!
//! [`HtmlReader::with_custom_element`] maps an element the reader does not
//! know to a `StartCustomBlock` / `EndCustomBlock` pair, carrying the
//! element's attributes. This is how a schema extension enters the event
//! stream; see "Schema Extensions" in [`docspec_core::event`].
//!
//! ```
//! use docspec_html_reader::{EventSource, HtmlReader};
//!
//! let mut reader = HtmlReader::from_str(r#"<x-alert type="warning">Careful</x-alert>"#)
//!     .with_custom_element("x-alert", "alert");
//! let mut names = Vec::new();
//! while let Some(event) = reader.next_event()? {
//!     if let docspec_core::Event::StartCustomBlock { name, .. } = event {
//!         names.push(name);
//!     }
//! }
//! assert_eq!(names, ["alert"]);
//! # Ok::<(), docspec_core::Error>(())
//! ```
//!
//! # Unsupported Elements
//!
//! All other HTML elements are silently ignored. Text content inside inline
//! elements (e.g., `<strong>`, `<em>`) is preserved as `Text` events, but
//! the formatting structure is dropped.
//!
//! # Malformed Markup
//!
//! Markup mistakes that browsers recover from, such as a bare `<` in text or
//! `&amp` without its semicolon, are recovered the same way. Only I/O failures
//! and text that is not valid UTF-8 return an error.
//!
//! # Streaming
//!
//! `HtmlReader` streams its source via `html5gum::IoReader`'s 16 KB sliding-window
//! buffer. Memory usage is constant regardless of document size — the document need
//! not fit in memory. Both [`HtmlReader::from_str`] and [`HtmlReader::from_reader`]
//! use this streaming path internally.

extern crate alloc;

use alloc::collections::{BTreeMap, VecDeque};
use std::io::{Cursor, Read, Seek};

pub use docspec_core::EventSource;
use docspec_core::{AttributeValue, Attributes, Event, Result};
use html5gum::{IoReader, Tokenizer};

const P: &[u8] = b"p";

/// Document processing phase.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// `EndDocument` has been emitted.
    Finished,
    /// `StartDocument` not yet emitted.
    NotStarted,
    /// Processing events between `StartDocument` and `EndDocument`.
    Running,
}

/// A streaming HTML reader that implements [`EventSource`].
///
/// `HtmlReader` parses HTML using `html5gum` and emits `DocSpec` events
/// one at a time. Only `<p>` paragraph elements and elements registered with
/// [`HtmlReader::with_custom_element`] are recognized; all other elements are
/// silently ignored.
///
/// # Example
///
/// ```
/// use docspec_html_reader::{HtmlReader, EventSource};
///
/// let mut reader = HtmlReader::from_str("<p>hello</p>");
/// while let Some(event) = reader.next_event()? {
///     // Process events...
/// }
/// # Ok::<(), docspec_core::Error>(())
/// ```
pub struct HtmlReader {
    /// Registered custom elements: lowercase tag name to custom block name.
    custom_elements: BTreeMap<Vec<u8>, String>,
    /// Whether the reader is currently inside a `<p>` element.
    in_paragraph: bool,
    /// Tag names of the custom elements currently open, outermost first.
    open_custom_elements: Vec<Vec<u8>>,
    /// Document processing phase.
    phase: Phase,
    /// Queue of `DocSpec` events to emit.
    queue: VecDeque<Event>,
    /// The html5gum tokenizer iterator.
    tokens: Tokenizer<IoReader<Box<dyn Read>>>,
}

/// Decodes bytes from the HTML source as UTF-8.
fn decode_utf8<'a>(bytes: &'a [u8], what: &str) -> Result<&'a str> {
    core::str::from_utf8(bytes).map_err(|e| docspec_core::Error::Parse {
        message: format!("invalid UTF-8 in HTML {what}: {e}"),
        position: None,
    })
}

impl HtmlReader {
    /// Emits `EndParagraph` if a paragraph is open.
    fn close_paragraph(&mut self) {
        if self.in_paragraph {
            self.queue.push_back(Event::EndParagraph);
            self.in_paragraph = false;
        }
    }

    /// Pops the front event from the queue, if any.
    fn drain_queue(&mut self) -> Option<Event> {
        self.queue.pop_front()
    }

    fn from_boxed_reader(reader: Box<dyn Read>) -> Self {
        Self {
            custom_elements: BTreeMap::new(),
            in_paragraph: false,
            open_custom_elements: Vec::new(),
            phase: Phase::NotStarted,
            queue: VecDeque::new(),
            tokens: Tokenizer::new(IoReader::new(reader)),
        }
    }

    /// Creates an `HtmlReader` from any `Read + Seek` source.
    ///
    /// The source is streamed via `html5gum::IoReader`'s 16 KB sliding-window
    /// buffer. Memory usage is constant regardless of document size.
    ///
    /// The `Seek` bound is required for API symmetry with other `DocSpec` readers
    /// (e.g., `DocxReader`), even though `html5gum::IoReader` only needs `Read`.
    ///
    /// # Errors
    ///
    /// This constructor does not read from the source eagerly and therefore
    /// currently cannot fail.
    #[inline]
    pub fn from_reader<R>(reader: R) -> Result<Self>
    where
        R: Read + Seek + 'static,
    {
        let boxed: Box<dyn Read> = Box::new(reader);
        Ok(Self::from_boxed_reader(boxed))
    }

    /// Creates an `HtmlReader` from a string slice.
    ///
    /// The input bytes are copied into an owned `Vec<u8>` and streamed via
    /// `html5gum::IoReader`'s 16 KB sliding-window buffer.
    #[expect(
        clippy::should_implement_trait,
        reason = "Public API requires an infallible constructor named from_str."
    )]
    #[inline]
    #[must_use]
    pub fn from_str(input: &str) -> Self {
        let bytes: Vec<u8> = input.as_bytes().to_vec();
        let reader: Box<dyn Read> = Box::new(Cursor::new(bytes));
        Self::from_boxed_reader(reader)
    }

    /// Translates an end tag token into queued events.
    fn handle_end_tag(&mut self, tag: &html5gum::EndTag<()>) {
        if *tag.name == *P {
            self.close_paragraph();
            return;
        }
        // The end tag of a custom element closes that element and every custom
        // element still open inside it. Orphan and unknown end tags are ignored.
        let Some(position) = self
            .open_custom_elements
            .iter()
            .rposition(|open| *open == *tag.name)
        else {
            return;
        };
        self.close_paragraph();
        for _ in self.open_custom_elements.drain(position..) {
            self.queue.push_back(Event::EndCustomBlock);
        }
    }

    /// Handles end-of-input: auto-closes any open paragraph and custom
    /// elements, then emits `EndDocument`.
    fn handle_eof(&mut self) {
        self.close_paragraph();
        for _ in self.open_custom_elements.drain(..) {
            self.queue.push_back(Event::EndCustomBlock);
        }
        self.queue.push_back(Event::EndDocument);
        self.phase = Phase::Finished;
    }

    /// Opens a custom block for a registered custom element.
    ///
    /// The `id` attribute becomes the block identifier; every other attribute
    /// is carried as a string attribute.
    ///
    /// # Errors
    ///
    /// Returns `Err` if an attribute name or value is not valid UTF-8.
    fn handle_custom_start_tag(
        &mut self,
        tag: &html5gum::StartTag<()>,
        name: String,
    ) -> Result<()> {
        let mut attributes = Attributes::new();
        let mut id = None;
        for (key_bytes, value_bytes) in &tag.attributes {
            let key = decode_utf8(key_bytes, "attribute name")?;
            let value = decode_utf8(value_bytes, "attribute value")?.to_string();
            if key == "id" {
                id = Some(value);
            } else {
                attributes.insert(key.to_string(), AttributeValue::String(value));
            }
        }
        // A custom block is block-level: it ends the open paragraph.
        self.close_paragraph();
        self.open_custom_elements.push(tag.name.to_vec());
        self.queue.push_back(Event::StartCustomBlock {
            attributes,
            id,
            name,
        });
        Ok(())
    }

    /// Translates a start tag token into queued events.
    ///
    /// # Errors
    ///
    /// Returns `Err` if an attribute of a custom element is not valid UTF-8.
    fn handle_start_tag(&mut self, tag: &html5gum::StartTag<()>) -> Result<()> {
        if let Some(name) = self.custom_elements.get(tag.name.as_slice()) {
            return self.handle_custom_start_tag(tag, name.clone());
        }
        if *tag.name != *P {
            // All other tags: silently ignore
            return Ok(());
        }
        // `</p>` is optional in HTML and paragraphs cannot nest: a `<p>`
        // start tag closes the open paragraph before opening its own.
        self.close_paragraph();
        // HTML ignores the self-closing flag on `<p/>`: it is a plain start tag.
        self.open_paragraph();
        Ok(())
    }

    /// Translates a text token into a queued event.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the text bytes are not valid UTF-8.
    fn handle_text(&mut self, text_bytes: &[u8]) -> Result<()> {
        // Text directly inside a custom element gets its own paragraph, so the
        // custom block's children are well-formed block content.
        if !self.in_paragraph
            && !self.open_custom_elements.is_empty()
            && !text_bytes.iter().all(u8::is_ascii_whitespace)
        {
            self.open_paragraph();
        }
        if self.in_paragraph {
            let text = decode_utf8(text_bytes, "text")?;
            self.queue.push_back(Event::Text {
                content: text.to_string(),
            });
        }
        Ok(())
    }

    /// Emits `StartParagraph`.
    fn open_paragraph(&mut self) {
        self.queue.push_back(Event::StartParagraph {
            alignment: None,
            id: None,
        });
        self.in_paragraph = true;
    }

    /// Maps the HTML element `tag` to a custom block called `name`.
    ///
    /// Each `<tag>` element is emitted as a
    /// [`StartCustomBlock`](Event::StartCustomBlock) /
    /// [`EndCustomBlock`](Event::EndCustomBlock) pair. The element's `id`
    /// attribute becomes the block identifier and its other attributes are
    /// carried as string attributes. Text directly inside the element is
    /// wrapped in a paragraph. Tag names match case-insensitively.
    #[inline]
    #[must_use]
    pub fn with_custom_element(mut self, tag: &str, name: &str) -> Self {
        self.custom_elements
            .insert(tag.to_ascii_lowercase().into_bytes(), name.to_string());
        self
    }
}

impl EventSource for HtmlReader {
    #[inline]
    fn next_event(&mut self) -> Result<Option<Event>> {
        loop {
            if let Some(event) = self.drain_queue() {
                return Ok(Some(event));
            }

            match self.phase {
                Phase::NotStarted => {
                    self.phase = Phase::Running;
                    self.queue.push_back(Event::StartDocument {
                        id: None,
                        language: None,
                        metadata: None,
                    });
                }
                Phase::Finished => {
                    return Ok(None);
                }
                Phase::Running => {
                    let Some(result) = self.tokens.next() else {
                        self.handle_eof();
                        continue;
                    };
                    match result {
                        Ok(token) => match token {
                            html5gum::Token::StartTag(tag) => {
                                self.handle_start_tag(&tag)?;
                            }
                            html5gum::Token::EndTag(tag) => {
                                self.handle_end_tag(&tag);
                            }
                            html5gum::Token::String(spanned) => {
                                self.handle_text(&spanned.value.0)?;
                            }
                            // A `Token::Error` is a WHATWG parse error that html5gum has
                            // already recovered from the way browsers do; the tokens that
                            // follow carry the recovered content, so it is not fatal.
                            html5gum::Token::Comment(_)
                            | html5gum::Token::Doctype(_)
                            | html5gum::Token::Error(_) => {}
                        },
                        Err(source) => return Err(docspec_core::Error::Io { source }),
                    }
                }
            }
        }
    }
}

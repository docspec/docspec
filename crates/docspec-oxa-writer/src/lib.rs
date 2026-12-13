#![forbid(unsafe_code)]
//! `DocSpec` event stream to `oxa.dev` JSON writer.
//!
//! This crate provides a streaming [`OxaWriter`] that implements [`EventSink`] to convert
//! `DocSpec` event streams into `oxa.dev` JSON format.
//!
//! **Experimental.** This writer emits paragraphs, headings, thematic breaks and their
//! text, and nothing else. Lists, tables, links, images and text styles are silently
//! dropped. Do not rely on it where fidelity matters.
//!
//! # Design
//!
//! The writer emits JSON tokens directly to the underlying `Write` as events arrive using
//! `docspec-json` for streaming JSON output. Memory usage is constant regardless of document size.
//!
//! # Supported Events
//!
//! - `StartDocument` / `EndDocument` — document root
//! - `StartParagraph` / `EndParagraph` — paragraph blocks
//! - `StartHeading` / `EndHeading` — heading blocks, levels above 6 clamped to 6
//! - `ThematicBreak` — section separator between blocks
//! - `Text` — inline text content
//!
//! # Example
//!
//! ```
//! use docspec_core::{Event, EventSink, Result};
//! use docspec_oxa_writer::OxaWriter;
//!
//! let mut buf = Vec::<u8>::new();
//! let mut writer = OxaWriter::new(&mut buf);
//! writer.handle_event(Event::StartDocument { id: None, language: None, metadata: None })?;
//! writer.handle_event(Event::StartParagraph { alignment: None, id: None })?;
//! writer.handle_event(Event::Text {
//!     content: "Hello".to_string(),
//! })?;
//! writer.handle_event(Event::EndParagraph)?;
//! writer.handle_event(Event::EndDocument)?;
//! writer.finish()?;
//! let json = String::from_utf8(buf).map_err(|err| docspec_core::Error::Other {
//!     message: err.to_string(),
//! })?;
//! assert_eq!(
//!     json,
//!     r#"{"type":"Document","children":[{"type":"Paragraph","children":[{"type":"Text","value":"Hello"}]}]}"#
//! );
//! # Ok::<(), docspec_core::Error>(())
//! ```

use std::io::Write;

use docspec_core::{Event, EventSink, Result};
use docspec_json::{JsonEmitter, StrusonBackend};

/// Streaming writer that converts a `DocSpec` event stream into `oxa.dev` JSON.
///
/// # Supported Events
///
/// - `StartDocument` / `EndDocument`
/// - `StartParagraph` / `EndParagraph`
/// - `StartHeading` / `EndHeading`
/// - `ThematicBreak`
/// - `Text` (content only, styles dropped)
///
/// All other events are silently ignored (no error, no panic).
pub struct OxaWriter<W: Write> {
    document_open: bool,
    in_block: bool,
    json: JsonEmitter<StrusonBackend<W>>,
}

impl<W: Write> OxaWriter<W> {
    /// Close the currently open paragraph or heading, if any. No-op when no block is open.
    fn close_block(&mut self) -> Result<()> {
        if !self.in_block {
            return Ok(());
        }
        self.json.close_array()?;
        self.json.close_object()?;
        self.in_block = false;
        Ok(())
    }

    /// Create a new `OxaWriter` that writes to `writer`.
    #[inline]
    #[must_use]
    pub fn new(writer: W) -> Self {
        Self {
            document_open: false,
            in_block: false,
            json: JsonEmitter::new(StrusonBackend::new(writer)),
        }
    }
}

impl<W: Write> EventSink for OxaWriter<W> {
    #[inline]
    fn finish(self) -> Result<()> {
        self.json.finish().map(|_| ())
    }

    #[inline]
    fn handle_event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::StartDocument { .. } => {
                if self.document_open {
                    return Ok(());
                }
                self.json.open_object()?;
                self.json.key("type").value("Document")?;
                self.json.key("children").open_array()?;
                self.document_open = true;
                Ok(())
            }
            Event::EndDocument => {
                if !self.document_open {
                    return Ok(());
                }
                self.close_block()?;
                self.json.close_array()?;
                self.json.close_object()?;
                self.document_open = false;
                Ok(())
            }
            Event::StartParagraph { .. } => {
                if !self.document_open || self.in_block {
                    return Ok(());
                }
                self.json.open_object()?;
                self.json.key("type").value("Paragraph")?;
                self.json.key("children").open_array()?;
                self.in_block = true;
                Ok(())
            }
            Event::StartHeading { level, .. } => {
                if !self.document_open || self.in_block {
                    return Ok(());
                }
                self.json.open_object()?;
                self.json.key("type").value("Heading")?;
                self.json.key("level").value(level.clamp(1, 6))?;
                self.json.key("children").open_array()?;
                self.in_block = true;
                Ok(())
            }
            Event::EndParagraph | Event::EndHeading => self.close_block(),
            Event::ThematicBreak { .. } => {
                if !self.document_open || self.in_block {
                    return Ok(());
                }
                self.json.object(|j| j.key("type").value("ThematicBreak"))
            }
            Event::Text { content } => {
                if !self.in_block {
                    return Ok(());
                }
                self.json.object(|j| {
                    j.key("type").value("Text")?;
                    j.key("value").value(content.as_str())
                })
            }
            // Every other event is unsupported by this writer and ignored.
            _ => Ok(()),
        }
    }
}

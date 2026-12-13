#![forbid(unsafe_code)]

//! Streaming HTML5 writer for `DocSpec` events.
//!
//! **Experimental.** This writer emits paragraphs, headings, thematic breaks and
//! text, and nothing else. Heading levels 1–6 become `<h1>`–`<h6>`; HTML has no
//! deeper level, so any other level becomes `<p>` and keeps its text. A thematic
//! break becomes `<hr>`. Lists, tables, links, images, text styles, block quotes,
//! preformatted blocks, line breaks and soft breaks are all silently dropped, as is any `Text` event that arrives outside a paragraph or heading. Do
//! not rely on this writer where fidelity matters.

use docspec_core::{Event, EventSink, Result};
use html5ever::serialize::{HtmlSerializer, SerializeOpts, Serializer as _};
use html5ever::{local_name, ns, LocalName, QualName};
use std::io::Write;

const BODY: LocalName = local_name!("body");
const HEADINGS: [LocalName; 6] = [
    local_name!("h1"),
    local_name!("h2"),
    local_name!("h3"),
    local_name!("h4"),
    local_name!("h5"),
    local_name!("h6"),
];
const HR: LocalName = local_name!("hr");
const HTML: LocalName = local_name!("html");
const P: LocalName = local_name!("p");

/// The block whose element is currently open.
enum Block {
    /// A heading, holding the element it was written as.
    Heading(LocalName),
    Paragraph,
}

/// A streaming HTML5 writer for `DocSpec` events.
///
/// Writes HTML5 markup directly to the underlying `Write` as events arrive.
/// Implements [`EventSink`] for integration with the `DocSpec` pipeline.
///
/// # Type Parameters
///
/// * `W` - Any type implementing [`Write`]
pub struct HtmlWriter<W: Write> {
    finished: bool,
    open_block: Option<Block>,
    serializer: HtmlSerializer<W>,
    started: bool,
}

impl<W: Write> HtmlWriter<W> {
    fn close(&mut self, local: LocalName) -> Result<()> {
        let name = QualName::new(None, ns!(html), local);
        self.serializer.end_elem(name)?;
        Ok(())
    }

    /// Creates a new `HtmlWriter` that writes to the given writer.
    #[inline]
    #[must_use]
    pub fn new(writer: W) -> Self {
        Self {
            serializer: HtmlSerializer::new(writer, SerializeOpts::default()),
            started: false,
            finished: false,
            open_block: None,
        }
    }

    fn open(&mut self, local: LocalName) -> Result<()> {
        let name = QualName::new(None, ns!(html), local);
        self.serializer
            .start_elem(name, core::iter::empty::<(&QualName, &str)>())?;
        Ok(())
    }
}

impl<W: Write> EventSink for HtmlWriter<W> {
    #[inline]
    fn finish(mut self) -> Result<()> {
        self.serializer.writer.flush()?;
        Ok(())
    }

    #[inline]
    fn handle_event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::StartDocument { .. } => {
                if !self.started && !self.finished {
                    self.open(HTML)?;
                    self.open(BODY)?;
                    self.started = true;
                }
            }
            Event::EndDocument => {
                if self.started && !self.finished {
                    match self.open_block.take() {
                        Some(Block::Heading(name)) => self.close(name)?,
                        Some(Block::Paragraph) => self.close(P)?,
                        None => {}
                    }
                    self.close(BODY)?;
                    self.close(HTML)?;
                    self.finished = true;
                }
            }
            Event::StartParagraph { .. } => {
                if self.started && !self.finished && self.open_block.is_none() {
                    self.open(P)?;
                    self.open_block = Some(Block::Paragraph);
                }
            }
            Event::EndParagraph => {
                if matches!(self.open_block, Some(Block::Paragraph)) {
                    self.close(P)?;
                    self.open_block = None;
                }
            }
            Event::StartHeading { level, .. } => {
                if self.started && !self.finished && self.open_block.is_none() {
                    let name = level
                        .checked_sub(1)
                        .and_then(|index| HEADINGS.get(usize::from(index)).cloned())
                        .unwrap_or(P);
                    self.open(name.clone())?;
                    self.open_block = Some(Block::Heading(name));
                }
            }
            Event::EndHeading => {
                if let Some(Block::Heading(name)) = &self.open_block {
                    self.close(name.clone())?;
                    self.open_block = None;
                }
            }
            Event::ThematicBreak { .. } => {
                if self.started && !self.finished && self.open_block.is_none() {
                    // Close it too: the serializer drops all output after an unclosed void element.
                    self.open(HR)?;
                    self.close(HR)?;
                }
            }
            Event::Text { content } if self.open_block.is_some() => {
                self.serializer.write_text(&content)?;
            }
            _ => {
                // Every other event (lists, tables, links, images, text styles, line and
                // soft breaks, and Text outside a paragraph or heading) is dropped; see the
                // crate docs.
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic_in_result_fn, clippy::unwrap_used)]

    use super::HtmlWriter;
    use docspec_core::{Event, EventSink as _, Result};

    fn assert_output(events: impl IntoIterator<Item = Event>, expected: &str) {
        let mut buf: Vec<u8> = Vec::new();
        let writer = HtmlWriter::new(&mut buf);
        let _r = docspec_test_utils::try_drive(writer, events);
        let output = String::from_utf8(buf).unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn autoclose_paragraph_on_enddocument() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "oops".to_string(),
                },
                Event::EndDocument,
            ],
            "<html><body><p>oops</p></body></html>",
        );
    }

    #[test]
    fn double_start_document_is_noop() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::EndDocument,
            ],
            "<html><body></body></html>",
        );
    }

    #[test]
    fn empty_document_exact_output() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::EndDocument,
            ],
            "<html><body></body></html>",
        );
    }

    #[test]
    fn end_paragraph_without_start() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::EndParagraph,
                Event::EndDocument,
            ],
            "<html><body></body></html>",
        );
    }

    #[test]
    fn escapes_special_chars() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "a & b < c > d".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ],
            "<html><body><p>a &amp; b &lt; c &gt; d</p></body></html>",
        );
    }

    #[test]
    fn finish_after_normal_document_succeeds() -> Result<()> {
        let mut buf: Vec<u8> = Vec::new();
        let mut writer = HtmlWriter::new(&mut buf);
        writer.handle_event(Event::StartDocument {
            id: None,
            language: None,
            metadata: None,
        })?;
        writer.handle_event(Event::StartParagraph {
            alignment: None,
            id: None,
        })?;
        writer.handle_event(Event::Text {
            content: "hello".to_string(),
        })?;
        writer.handle_event(Event::EndParagraph)?;
        writer.handle_event(Event::EndDocument)?;
        writer.finish()
    }

    #[test]
    fn heading_paragraph_and_break() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::StartHeading { level: 1, id: None },
                Event::EndHeading,
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "x".to_string(),
                },
                Event::EndParagraph,
                Event::ThematicBreak { id: None },
                Event::EndDocument,
            ],
            "<html><body><h1></h1><p>x</p><hr></body></html>",
        );
    }

    #[test]
    fn paragraph_with_text() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "hello".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ],
            "<html><body><p>hello</p></body></html>",
        );
    }

    #[test]
    fn start_paragraph_while_in_paragraph() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "x".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ],
            "<html><body><p>x</p></body></html>",
        );
    }

    #[test]
    fn text_outside_paragraph_ignored() {
        assert_output(
            [
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::Text {
                    content: "ignored".to_string(),
                },
                Event::EndDocument,
            ],
            "<html><body></body></html>",
        );
    }

    fn doc(blocks: impl IntoIterator<Item = Event>) -> Vec<Event> {
        let mut events = vec![Event::StartDocument {
            id: None,
            language: None,
            metadata: None,
        }];
        events.extend(blocks);
        events.push(Event::EndDocument);
        events
    }

    fn heading(level: u8, content: &str) -> [Event; 3] {
        [
            Event::StartHeading { level, id: None },
            Event::Text {
                content: content.to_string(),
            },
            Event::EndHeading,
        ]
    }

    #[test]
    fn heading_levels_map_to_h1_through_h6_and_others_to_p() {
        for (level, expected) in [
            (0, "<p>t</p>"),
            (1, "<h1>t</h1>"),
            (2, "<h2>t</h2>"),
            (3, "<h3>t</h3>"),
            (4, "<h4>t</h4>"),
            (5, "<h5>t</h5>"),
            (6, "<h6>t</h6>"),
            (7, "<p>t</p>"),
            (9, "<p>t</p>"),
        ] {
            assert_output(
                doc(heading(level, "t")),
                &format!("<html><body>{expected}</body></html>"),
            );
        }
    }

    #[test]
    fn heading_text_is_escaped() {
        assert_output(
            doc(heading(2, "a & <b>")),
            "<html><body><h2>a &amp; &lt;b&gt;</h2></body></html>",
        );
    }

    #[test]
    fn autoclose_heading_on_enddocument() {
        assert_output(
            doc([
                Event::StartHeading { level: 3, id: None },
                Event::Text {
                    content: "open".to_string(),
                },
            ]),
            "<html><body><h3>open</h3></body></html>",
        );
    }

    #[test]
    fn autoclose_deep_heading_on_enddocument() {
        assert_output(
            doc([Event::StartHeading { level: 8, id: None }]),
            "<html><body><p></p></body></html>",
        );
    }

    #[test]
    fn block_starts_inside_heading_are_ignored() {
        assert_output(
            doc([
                Event::StartHeading { level: 1, id: None },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::StartHeading { level: 2, id: None },
                Event::Text {
                    content: "x".to_string(),
                },
                Event::EndParagraph,
                Event::Text {
                    content: "y".to_string(),
                },
                Event::EndHeading,
            ]),
            "<html><body><h1>xy</h1></body></html>",
        );
    }

    #[test]
    fn end_heading_inside_paragraph_is_ignored() {
        assert_output(
            doc([
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::EndHeading,
                Event::Text {
                    content: "still p".to_string(),
                },
                Event::EndParagraph,
            ]),
            "<html><body><p>still p</p></body></html>",
        );
    }

    #[test]
    fn heading_before_start_document_is_ignored() {
        let mut events = heading(1, "early").to_vec();
        events.extend(doc([]));
        assert_output(events, "<html><body></body></html>");
    }

    #[test]
    fn heading_after_end_document_is_ignored() {
        let mut events = doc([]);
        events.extend(heading(1, "late"));
        assert_output(events, "<html><body></body></html>");
    }

    #[test]
    fn thematic_break_alone() {
        assert_output(
            doc([Event::ThematicBreak { id: None }]),
            "<html><body><hr></body></html>",
        );
    }

    #[test]
    fn output_continues_after_thematic_break() {
        assert_output(
            doc([
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "a".to_string(),
                },
                Event::EndParagraph,
                Event::ThematicBreak { id: None },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "b".to_string(),
                },
                Event::EndParagraph,
            ]),
            "<html><body><p>a</p><hr><p>b</p></body></html>",
        );
    }

    #[test]
    fn thematic_break_inside_block_is_ignored() {
        assert_output(
            doc([
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "a".to_string(),
                },
                Event::ThematicBreak { id: None },
                Event::Text {
                    content: "b".to_string(),
                },
                Event::EndParagraph,
            ]),
            "<html><body><p>ab</p></body></html>",
        );
    }

    #[test]
    fn thematic_break_outside_document_is_ignored() {
        let mut events = vec![Event::ThematicBreak { id: None }];
        events.extend(doc([]));
        events.push(Event::ThematicBreak { id: None });
        assert_output(events, "<html><body></body></html>");
    }

    #[test]
    fn orphan_end_document_produces_empty_output() {
        assert_output([Event::EndDocument], "");
    }
}

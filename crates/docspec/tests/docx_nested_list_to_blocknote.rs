//! End-to-end integration test: nested numbered DOCX list → `BlockNote` pipeline.
//!
//! Regression test for issue #657. The counter of a nested level was never reset, so
//! the outline "1. a. b. 2. a. b." came out as "1. a. b. 2. c. d.".

#![cfg(all(feature = "docx", feature = "blocknote-writer"))]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::tests_outside_test_module,
    clippy::unused_trait_names,
    clippy::doc_markdown,
    clippy::doc_paragraphs_missing_punctuation
)]

use std::io::Cursor;

use serde_json::json;

use docspec::writers::BlockNoteWriter;
use docspec::{AnyReader, EventSink as _, EventSource as _, InputFormat, StackTrackingSink};
use docspec_test_utils::{assert_json_eq, synth_docx_with_entries, CompressionMethod};

const ROOT_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

const DOCUMENT_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/></Relationships>"#;

/// Level 0 is "1.", level 1 is "a.".
const NUMBERING: &str = r#"<?xml version="1.0"?><w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="lowerLetter"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#;

fn docx_to_blocknote(paragraphs: &[(u32, &str)]) -> String {
    let body: Vec<String> = paragraphs
        .iter()
        .map(|(ilvl, text)| {
            format!(
                r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{ilvl}"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
            )
        })
        .collect();
    let body = body.concat();
    let document = format!(
        r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
    );
    let bytes = synth_docx_with_entries(&[
        (
            "_rels/.rels",
            CompressionMethod::Deflated,
            ROOT_RELS.as_bytes(),
        ),
        (
            "word/_rels/document.xml.rels",
            CompressionMethod::Deflated,
            DOCUMENT_RELS.as_bytes(),
        ),
        (
            "word/numbering.xml",
            CompressionMethod::Deflated,
            NUMBERING.as_bytes(),
        ),
        (
            "word/document.xml",
            CompressionMethod::Deflated,
            document.as_bytes(),
        ),
    ]);
    let mut reader = AnyReader::from_reader(InputFormat::Docx, Cursor::new(bytes)).unwrap();

    let mut buf = Vec::<u8>::new();
    let mut writer = StackTrackingSink::new(BlockNoteWriter::new(&mut buf));
    while let Some(event) = reader.next_event().unwrap() {
        writer.handle_event(event).unwrap();
    }
    writer.finish().unwrap();

    String::from_utf8(buf).expect("BlockNote output must be valid UTF-8")
}

/// Each parent's nested list starts at 1.
#[test]
fn nested_numbered_list_starts_at_one_under_each_parent() {
    assert_json_eq(
        &docx_to_blocknote(&[
            (0, "one"),
            (1, "one-a"),
            (1, "one-b"),
            (0, "two"),
            (1, "two-a"),
            (1, "two-b"),
        ]),
        json!([
            {
                "type": "numberedListItem",
                "props": {"start": 1},
                "content": [{"type": "text", "text": "one", "styles": {}}],
                "children": [
                    {
                        "type": "numberedListItem",
                        "props": {"start": 1},
                        "content": [{"type": "text", "text": "one-a", "styles": {}}],
                        "children": []
                    },
                    {
                        "type": "numberedListItem",
                        "content": [{"type": "text", "text": "one-b", "styles": {}}],
                        "children": []
                    }
                ]
            },
            {
                "type": "numberedListItem",
                "content": [{"type": "text", "text": "two", "styles": {}}],
                "children": [
                    {
                        "type": "numberedListItem",
                        "props": {"start": 1},
                        "content": [{"type": "text", "text": "two-a", "styles": {}}],
                        "children": []
                    },
                    {
                        "type": "numberedListItem",
                        "content": [{"type": "text", "text": "two-b", "styles": {}}],
                        "children": []
                    }
                ]
            }
        ]),
    );
}

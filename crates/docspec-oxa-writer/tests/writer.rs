//! Unit tests for `OxaWriter` event emission.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[cfg(test)]
mod tests {
    use docspec_core::{Error, Event, ImageSource, TextStyleKind};
    use docspec_oxa_writer::OxaWriter;
    use docspec_test_utils::assert_json_eq;
    use docspec_test_utils::builders::{start_document, start_paragraph, text};
    use serde_json::{json, Value};

    fn run(events: Vec<Event>) -> Value {
        let s = run_raw(events);
        serde_json::from_str(&s).expect("valid JSON")
    }

    fn run_raw(events: Vec<Event>) -> String {
        let mut buf = Vec::new();
        let w = OxaWriter::new(&mut buf);
        docspec_test_utils::drive(w, events);
        String::from_utf8(buf).expect("utf-8")
    }

    fn try_run(events: Vec<Event>) -> docspec_core::Result<String> {
        let mut buf = Vec::new();
        let w = OxaWriter::new(&mut buf);
        docspec_test_utils::try_drive(w, events)?;
        String::from_utf8(buf).map_err(|err| Error::Other {
            message: err.to_string(),
        })
    }

    fn end_doc() -> Event {
        Event::EndDocument
    }

    fn end_para() -> Event {
        Event::EndParagraph
    }

    #[test]
    fn document_only() {
        let v = run(vec![start_document(), end_doc()]);
        assert_eq!(v, json!({"type": "Document", "children": []}));
    }

    #[test]
    fn single_paragraph_single_text() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text("Hello"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [{"type": "Text", "value": "Hello"}]
                }]
            })
        );
    }

    #[test]
    fn multi_paragraph_multi_text() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text("One"),
            end_para(),
            start_paragraph(),
            text("Two"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [
                    {
                        "type": "Paragraph",
                        "children": [{"type": "Text", "value": "One"}]
                    },
                    {
                        "type": "Paragraph",
                        "children": [{"type": "Text", "value": "Two"}]
                    }
                ]
            })
        );
    }

    #[test]
    fn empty_paragraph() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{"type": "Paragraph", "children": []}]
            })
        );
    }

    #[test]
    fn multiple_text_in_paragraph() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text("a"),
            text("b"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [
                        {"type": "Text", "value": "a"},
                        {"type": "Text", "value": "b"}
                    ]
                }]
            })
        );
    }

    #[test]
    fn unsupported_block_events_at_document_level_dropped() {
        let v = run(vec![
            start_document(),
            Event::Image {
                alt: None,
                decorative: false,
                id: None,
                source: ImageSource::Uri {
                    uri: "x".to_string(),
                },
                title: None,
            },
            end_doc(),
        ]);
        assert_eq!(v, json!({"type": "Document", "children": []}));
    }

    #[test]
    fn heading_with_text() {
        let v = run(vec![
            start_document(),
            Event::StartHeading { level: 2, id: None },
            text("Title"),
            Event::EndHeading,
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Heading",
                    "level": 2,
                    "children": [{"type": "Text", "value": "Title"}]
                }]
            })
        );
    }

    #[test]
    fn heading_level_above_six_is_clamped() {
        let v = run(vec![
            start_document(),
            Event::StartHeading { level: 9, id: None },
            text("Deep"),
            Event::EndHeading,
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Heading",
                    "level": 6,
                    "children": [{"type": "Text", "value": "Deep"}]
                }]
            })
        );
    }

    #[test]
    fn heading_inside_paragraph_is_ignored() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text("a"),
            Event::StartHeading { level: 1, id: None },
            text("b"),
            Event::EndHeading,
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [
                        {"type": "Text", "value": "a"},
                        {"type": "Text", "value": "b"}
                    ]
                }]
            })
        );
    }

    #[test]
    fn heading_before_document_is_ignored() {
        let v = run(vec![
            Event::StartHeading { level: 1, id: None },
            text("x"),
            Event::EndHeading,
            start_document(),
            end_doc(),
        ]);
        assert_eq!(v, json!({"type": "Document", "children": []}));
    }

    #[test]
    fn paragraph_after_heading() {
        let v = run(vec![
            start_document(),
            Event::StartHeading { level: 1, id: None },
            text("Title"),
            Event::EndHeading,
            start_paragraph(),
            text("Body"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [
                    {
                        "type": "Heading",
                        "level": 1,
                        "children": [{"type": "Text", "value": "Title"}]
                    },
                    {
                        "type": "Paragraph",
                        "children": [{"type": "Text", "value": "Body"}]
                    }
                ]
            })
        );
    }

    #[test]
    fn thematic_break_between_paragraphs() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text("a"),
            end_para(),
            Event::ThematicBreak { id: None },
            start_paragraph(),
            text("b"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [
                    {"type": "Paragraph", "children": [{"type": "Text", "value": "a"}]},
                    {"type": "ThematicBreak"},
                    {"type": "Paragraph", "children": [{"type": "Text", "value": "b"}]}
                ]
            })
        );
    }

    #[test]
    fn thematic_break_inside_paragraph_is_ignored() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text("a"),
            Event::ThematicBreak { id: None },
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{"type": "Paragraph", "children": [{"type": "Text", "value": "a"}]}]
            })
        );
    }

    #[test]
    fn thematic_break_before_document_is_ignored() {
        let v = run(vec![
            Event::ThematicBreak { id: None },
            start_document(),
            end_doc(),
        ]);
        assert_eq!(v, json!({"type": "Document", "children": []}));
    }

    #[test]
    fn softbreak_becomes_space_and_linebreak_becomes_newline() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text("a"),
            Event::SoftBreak,
            text("b"),
            Event::LineBreak,
            text("c"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [
                        {"type": "Text", "value": "a"},
                        {"type": "Text", "value": " "},
                        {"type": "Text", "value": "b"},
                        {"type": "Text", "value": "\n"},
                        {"type": "Text", "value": "c"}
                    ]
                }]
            })
        );
    }

    #[test]
    fn breaks_outside_block_are_ignored() {
        let v = run(vec![
            start_document(),
            Event::SoftBreak,
            Event::LineBreak,
            end_doc(),
        ]);
        assert_eq!(v, json!({"type": "Document", "children": []}));
    }

    #[test]
    fn text_with_json_special_chars() {
        let json = run_raw(vec![
            start_document(),
            start_paragraph(),
            text("a\nb\t\"c\\d"),
            end_para(),
            end_doc(),
        ]);
        assert_json_eq(
            &json,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [{"type": "Text", "value": "a\nb\t\"c\\d"}]
                }]
            }),
        );
    }

    // # Reason: unicode/emoji literals are intentional content of this test.
    #[allow(clippy::non_ascii_literal)]
    #[test]
    fn text_with_unicode() {
        let json = run_raw(vec![
            start_document(),
            start_paragraph(),
            text("héllo 🎉 日本語"),
            end_para(),
            end_doc(),
        ]);
        assert_json_eq(
            &json,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [{"type": "Text", "value": "héllo 🎉 日本語"}]
                }]
            }),
        );
    }

    #[test]
    fn empty_string_text() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text(""),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [{"type": "Text", "value": ""}]
                }]
            })
        );
    }

    #[test]
    fn orphan_text_dropped() {
        let v = run(vec![
            text("before"),
            start_document(),
            start_paragraph(),
            end_para(),
            text("between"),
            start_paragraph(),
            text("inside"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [
                    {"type": "Paragraph", "children": []},
                    {
                        "type": "Paragraph",
                        "children": [{"type": "Text", "value": "inside"}]
                    }
                ]
            })
        );
    }

    #[test]
    fn orphan_end_paragraph_no_op() {
        let v = run(vec![start_document(), end_para(), end_doc()]);
        assert_eq!(v, json!({"type": "Document", "children": []}));
    }

    #[test]
    fn double_start_document_no_op() {
        let v = run(vec![
            start_document(),
            start_document(),
            start_paragraph(),
            text("x"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [{"type": "Text", "value": "x"}]
                }]
            })
        );
    }

    #[test]
    fn end_document_without_start_no_op() {
        let err = try_run(vec![end_doc()]).expect_err("expected Err");
        assert_eq!(
            err.to_string(),
            "JSON error: cannot finish: open containers remain or no root value written"
        );
    }

    #[test]
    fn nested_paragraph_no_op() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            start_paragraph(),
            text("a"),
            end_para(),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            json!({
                "type": "Document",
                "children": [{
                    "type": "Paragraph",
                    "children": [{"type": "Text", "value": "a"}]
                }]
            })
        );
    }

    #[test]
    fn styled_input_dropped() {
        let styled_events = vec![
            start_document(),
            start_paragraph(),
            Event::StartTextStyle {
                kind: TextStyleKind::Code,
                id: None,
            },
            text("x"),
            Event::EndTextStyle,
            end_para(),
            end_doc(),
        ];
        let unstyled_events = vec![
            start_document(),
            start_paragraph(),
            text("x"),
            end_para(),
            end_doc(),
        ];
        let styled_output = run_raw(styled_events);
        let unstyled_output = run_raw(unstyled_events);
        assert_eq!(styled_output, unstyled_output);
    }

    fn style(kind: TextStyleKind) -> Event {
        Event::StartTextStyle { kind, id: None }
    }

    fn para(children: &Value) -> Value {
        json!({
            "type": "Document",
            "children": [{"type": "Paragraph", "children": children}]
        })
    }

    #[test]
    fn bold_text_becomes_strong() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            text("a "),
            style(TextStyleKind::Bold),
            text("b"),
            Event::EndTextStyle,
            text(" c"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            para(&json!([
                {"type": "Text", "value": "a "},
                {"type": "Strong", "children": [{"type": "Text", "value": "b"}]},
                {"type": "Text", "value": " c"}
            ]))
        );
    }

    #[test]
    fn strong_nested_in_transparent_style() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            style(TextStyleKind::Underline),
            text("a"),
            style(TextStyleKind::Bold),
            text("b"),
            Event::EndTextStyle,
            text("c"),
            Event::EndTextStyle,
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            para(&json!([
                {"type": "Text", "value": "a"},
                {"type": "Strong", "children": [{"type": "Text", "value": "b"}]},
                {"type": "Text", "value": "c"}
            ]))
        );
    }

    #[test]
    fn style_outside_block_is_ignored() {
        let v = run(vec![
            start_document(),
            style(TextStyleKind::Bold),
            Event::EndTextStyle,
            end_doc(),
        ]);
        assert_eq!(v, json!({"type": "Document", "children": []}));
    }

    #[test]
    fn unclosed_styles_are_closed_with_their_block() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            style(TextStyleKind::Bold),
            style(TextStyleKind::Underline),
            text("a"),
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            para(&json!([
                {"type": "Strong", "children": [{"type": "Text", "value": "a"}]}
            ]))
        );
    }

    #[test]
    fn italic_text_becomes_emphasis() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            style(TextStyleKind::Italic),
            text("x"),
            Event::EndTextStyle,
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            para(&json!([
                {"type": "Emphasis", "children": [{"type": "Text", "value": "x"}]}
            ]))
        );
    }

    #[test]
    fn emphasis_nested_in_strong() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            style(TextStyleKind::Bold),
            text("a"),
            style(TextStyleKind::Italic),
            text("b"),
            Event::EndTextStyle,
            Event::EndTextStyle,
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            para(&json!([{
                "type": "Strong",
                "children": [
                    {"type": "Text", "value": "a"},
                    {"type": "Emphasis", "children": [{"type": "Text", "value": "b"}]}
                ]
            }]))
        );
    }

    #[test]
    fn subscript_text_becomes_subscript() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            style(TextStyleKind::Subscript),
            text("x"),
            Event::EndTextStyle,
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            para(&json!([
                {"type": "Subscript", "children": [{"type": "Text", "value": "x"}]}
            ]))
        );
    }

    #[test]
    fn superscript_text_becomes_superscript() {
        let v = run(vec![
            start_document(),
            start_paragraph(),
            style(TextStyleKind::Superscript),
            text("x"),
            Event::EndTextStyle,
            end_para(),
            end_doc(),
        ]);
        assert_eq!(
            v,
            para(&json!([
                {"type": "Superscript", "children": [{"type": "Text", "value": "x"}]}
            ]))
        );
    }
}

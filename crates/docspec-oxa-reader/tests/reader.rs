//! Integration tests for `OxaReader`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use docspec_core::{Event, TextStyleKind};
    use docspec_oxa_reader::{FirstPass, OxaReader, SecondPass};
    use docspec_oxa_writer::OxaWriter;
    use docspec_test_utils::builders::{start_document, start_paragraph, text};
    use docspec_test_utils::{collect_events, drive, try_collect_events};
    use serde_json::Value;

    const FIRST: [FirstPass; 5] = [
        FirstPass::Struson,
        FirstPass::Serde,
        FirstPass::JsonEventParser,
        FirstPass::Actson,
        FirstPass::Scanner,
    ];
    const SECOND: [SecondPass; 3] = [
        SecondPass::Struson,
        SecondPass::JsonEventParser,
        SecondPass::Actson,
    ];

    fn read_with(
        json: &str,
        first: FirstPass,
        second: SecondPass,
    ) -> docspec_core::Result<Vec<Event>> {
        let mut reader = OxaReader::with_passes(Cursor::new(json.to_owned()), first, second)?;
        try_collect_events(&mut reader)
    }

    /// Reads with every combination of passes, checks they agree, and returns the events.
    fn read(json: &str) -> Vec<Event> {
        let mut reader = OxaReader::from_reader(Cursor::new(json.to_owned())).unwrap();
        let events = collect_events(&mut reader);
        for first in FIRST {
            for second in SECOND {
                let other = read_with(json, first, second).map_err(|e| e.to_string());
                assert_eq!(other, Ok(events.clone()), "{first:?} + {second:?}");
            }
        }
        events
    }

    /// Returns the error every combination of passes agrees on.
    fn read_err(json: &str) -> String {
        let expected = read_with(json, FirstPass::Struson, SecondPass::Struson)
            .unwrap_err()
            .to_string();
        for first in FIRST {
            for second in SECOND {
                let other = read_with(json, first, second)
                    .map(|_| ())
                    .map_err(|e| e.to_string());
                assert_eq!(other, Err(expected.clone()), "{first:?} + {second:?}");
            }
        }
        expected
    }

    /// Returns each backend's JSON syntax error, in this order:
    /// each validating first pass (struson, serde, json-event-parser, actson) with
    /// the struson second pass, then each second pass (struson,
    /// json-event-parser, actson) after the non-validating scanner.
    fn read_errs(json: &str) -> Vec<String> {
        let err = |first, second| {
            read_with(json, first, second).map_or_else(|e| e.to_string(), |_| "no error".to_owned())
        };
        let validating = FIRST.iter().filter(|first| **first != FirstPass::Scanner);
        validating
            .map(|first| err(*first, SecondPass::Struson))
            .chain(SECOND.iter().map(|second| err(FirstPass::Scanner, *second)))
            .collect()
    }

    fn heading(level: u8) -> Event {
        Event::StartHeading { id: None, level }
    }

    fn style(kind: TextStyleKind) -> Event {
        Event::StartTextStyle { kind, id: None }
    }

    /// Writes every object's keys in reverse order, so payloads come before `type`.
    fn reversed(value: &Value) -> String {
        match value {
            Value::Object(map) => {
                let fields: Vec<String> = map
                    .iter()
                    .rev()
                    .map(|(key, val)| format!("{}:{}", Value::from(key.as_str()), reversed(val)))
                    .collect();
                format!("{{{}}}", fields.join(","))
            }
            Value::Array(items) => {
                let items: Vec<String> = items.iter().map(reversed).collect();
                format!("[{}]", items.join(","))
            }
            other => other.to_string(),
        }
    }

    const SAMPLE: &str = r#"{"type":"Document","children":[
        {"type":"Heading","level":2,"children":[{"type":"Text","value":"Title"}]},
        {"type":"Paragraph","children":[
            {"type":"Strong","children":[{"type":"Text","value":"b"},{"type":"Emphasis","children":[{"type":"Text","value":"bi"}]}]},
            {"type":"Subscript","children":[{"type":"Text","value":"2"}]},
            {"type":"Superscript","children":[{"type":"Text","value":"n"}]}
        ]},
        {"type":"ThematicBreak"}
    ]}"#;

    fn sample_events() -> Vec<Event> {
        vec![
            start_document(),
            heading(2),
            text("Title"),
            Event::EndHeading,
            start_paragraph(),
            style(TextStyleKind::Bold),
            text("b"),
            style(TextStyleKind::Italic),
            text("bi"),
            Event::EndTextStyle,
            Event::EndTextStyle,
            style(TextStyleKind::Subscript),
            text("2"),
            Event::EndTextStyle,
            style(TextStyleKind::Superscript),
            text("n"),
            Event::EndTextStyle,
            Event::EndParagraph,
            Event::ThematicBreak { id: None },
            Event::EndDocument,
        ]
    }

    #[test]
    fn reads_every_supported_node() {
        assert_eq!(read(SAMPLE), sample_events());
    }

    #[test]
    fn sorted_keys_give_the_same_events() {
        let value: Value = serde_json::from_str(SAMPLE).unwrap();
        // serde_json's default map is ordered by key, like `jq -S`.
        // Sorted, every container has `children` before `type` (and `level`).
        let sorted = serde_json::to_string(&value).unwrap();
        assert_eq!(read(&sorted), sample_events());
    }

    #[test]
    fn reversed_keys_give_the_same_events() {
        let value: Value = serde_json::from_str(SAMPLE).unwrap();
        // Reversed, every Text has `value` before `type`.
        let reversed = reversed(&value);
        assert_eq!(read(&reversed), sample_events());
    }

    #[test]
    fn value_before_type() {
        let json = r#"{"type":"Document","children":[{"type":"Paragraph","children":[{"value":"x","type":"Text"}]}]}"#;
        assert_eq!(
            read(json),
            vec![
                start_document(),
                start_paragraph(),
                text("x"),
                Event::EndParagraph,
                Event::EndDocument
            ]
        );
    }

    #[test]
    fn level_after_children() {
        let json = r#"{"type":"Document","children":[{"type":"Heading","children":[],"level":3}]}"#;
        assert_eq!(
            read(json),
            vec![
                start_document(),
                heading(3),
                Event::EndHeading,
                Event::EndDocument
            ]
        );
    }

    #[test]
    fn empty_nodes_start_and_end() {
        let json = r#"{"type":"Document","children":[{"type":"Paragraph"}]}"#;
        assert_eq!(
            read(json),
            vec![
                start_document(),
                start_paragraph(),
                Event::EndParagraph,
                Event::EndDocument
            ]
        );
        assert_eq!(
            read(r#"{"type":"Document"}"#),
            vec![start_document(), Event::EndDocument]
        );
    }

    #[test]
    fn unknown_nodes_are_dropped_with_their_children() {
        // The out-of-order Paragraph inside the unknown node still uses up its recorded header.
        let json = r#"{"type":"Document","children":[
            {"type":"Footnote","children":[{"children":[{"type":"Text","value":"gone"}],"type":"Paragraph"}]},
            {"children":[{"type":"Text","value":"kept"}],"type":"Paragraph"},
            {"type":"Document","children":[{"type":"Text","value":"nested root"}]},
            {"type":"InlineCode","value":"code"},
        {"type":"Break"}
        ]}"#;
        assert_eq!(
            read(json),
            vec![
                start_document(),
                start_paragraph(),
                text("kept"),
                Event::EndParagraph,
                Event::EndDocument
            ]
        );
    }

    #[test]
    fn unknown_keys_and_non_object_children_are_skipped() {
        let json = r#"{"version":"0.2","type":"Document","data":{"type":"Heading"},"children":[
            1, -1, 1.5, true, "s", null, [1, {"type":"Paragraph"}],
            {"type":"Paragraph","id":"p1","children":[{"type":"Text","value":"x","extra":[1,{"a":2}]}]}
        ]}"#;
        assert_eq!(
            read(json),
            vec![
                start_document(),
                start_paragraph(),
                text("x"),
                Event::EndParagraph,
                Event::EndDocument
            ]
        );
    }

    #[test]
    fn value_on_a_non_text_node_is_ignored() {
        let json = r#"{"type":"Document","children":[{"type":"Paragraph","value":"x","children":[{"type":"Text","value":"y"}]}]}"#;
        assert_eq!(
            read(json),
            vec![
                start_document(),
                start_paragraph(),
                text("y"),
                Event::EndParagraph,
                Event::EndDocument
            ]
        );
    }

    #[test]
    fn debug_shows_progress() {
        let json = r#"{"children":[],"type":"Document"}"#;
        let reader = OxaReader::with_first_pass(Cursor::new(json.to_owned()), FirstPass::Serde);
        assert_eq!(
            format!("{:?}", reader.unwrap()),
            "OxaReader { deferred: 1, depth: 0, .. }"
        );
        for second in SECOND {
            let other =
                OxaReader::with_passes(Cursor::new(json.to_owned()), FirstPass::Struson, second);
            assert_eq!(
                format!("{:?}", other.unwrap()),
                "OxaReader { deferred: 1, depth: 0, .. }"
            );
        }
    }

    #[test]
    fn round_trips_through_the_writer() {
        let events = vec![
            start_document(),
            heading(1),
            text("T"),
            Event::EndHeading,
            start_paragraph(),
            text("body"),
            Event::EndParagraph,
            Event::ThematicBreak { id: None },
            Event::EndDocument,
        ];
        let mut buf = Vec::new();
        drive(OxaWriter::new(&mut buf), events.clone());
        assert_eq!(read(&String::from_utf8(buf).unwrap()), events);
    }

    #[test]
    fn malformed_json_is_rejected() {
        assert_eq!(
            read_errs(r#"{"type":"Document","children":[}"#),
            vec![
                "JSON error: syntax error: JSON syntax error UnexpectedClosingBracket at path '$.children[0]', line 0, column 31 (data pos 31)".to_owned(),
                "JSON error: expected value at line 1 column 32".to_owned(),
                "JSON error: Parser error at line 1 column 32: Unexpected closing curly bracket, no array to close".to_owned(),
                "JSON error: syntax error: the parsed text is not valid JSON".to_owned(),
                // The scanner first pass notices the unclosed array itself.,
                "JSON error: unexpected end of JSON input".to_owned(),
                "JSON error: unexpected end of JSON input".to_owned(),
                "JSON error: unexpected end of JSON input".to_owned(),
            ]
        );
    }

    #[test]
    fn trailing_data_is_rejected() {
        assert_eq!(
            read_errs(r#"{"type":"Document"} x"#),
            vec![
                "JSON error: syntax error: JSON syntax error TrailingData at path '$', line 0, column 20 (data pos 20)".to_owned(),
                "JSON error: trailing characters at line 1 column 21".to_owned(),
                "JSON error: Parser error at line 1 column 21: Unexpected char: 'x'".to_owned(),
                "JSON error: syntax error: the parsed text is not valid JSON".to_owned(),
                // Known gap: the struson second pass stops reading once the root closes.,
                "no error".to_owned(),
                "JSON error: Parser error at line 1 column 21: Unexpected char: 'x'".to_owned(),
                "JSON error: syntax error: the parsed text is not valid JSON".to_owned(),
            ]
        );
    }

    #[test]
    fn malformed_literal_reaches_the_second_pass() {
        // The scanner passes `tru` through, so each second pass reports it.
        assert_eq!(
            read_errs(r#"{"type":"Document","children":[tru]}"#),
            vec![
                "JSON error: syntax error: JSON syntax error InvalidLiteral at path '$.children[0]', line 0, column 31 (data pos 31)".to_owned(),
                "JSON error: expected ident at line 1 column 35".to_owned(),
                "JSON error: Parser error at line 1 between columns 32 and column 35: true expected".to_owned(),
                "JSON error: syntax error: the parsed text is not valid JSON".to_owned(),
                "JSON error: syntax error: JSON syntax error InvalidLiteral at path '$.children[0]', line 0, column 31 (data pos 31)".to_owned(),
                "JSON error: Parser error at line 1 between columns 32 and column 35: true expected".to_owned(),
                "JSON error: syntax error: the parsed text is not valid JSON".to_owned(),
            ]
        );
    }

    #[test]
    fn root_must_be_a_document() {
        assert_eq!(
            read_err(r#"{"type":"Paragraph"}"#),
            "parse error: the root node must be a Document, found Paragraph"
        );
    }

    #[test]
    fn root_must_be_an_object() {
        assert_eq!(
            read_errs("[]"),
            vec![
                "JSON error: expected JSON value type Object but got Array at path '$', line 0, column 0 (data pos 0)".to_owned(),
                "JSON error: invalid type: sequence, expected an oxa.dev node object at line 1 column 1".to_owned(),
                "parse error: the root must be a JSON object".to_owned(),
                "parse error: the root must be a JSON object".to_owned(),
                "parse error: the root must be a JSON object".to_owned(),
                "parse error: the root must be a JSON object".to_owned(),
                "parse error: the root must be a JSON object".to_owned(),
            ]
        );
    }

    #[test]
    fn type_must_be_a_string() {
        assert_eq!(
            read_errs(r#"{"type":1}"#),
            vec![
                "JSON error: expected JSON value type String but got Number at path '$.type', line 0, column 8 (data pos 8)".to_owned(),
                "JSON error: invalid type: integer `1`, expected a node type string at line 1 column 10".to_owned(),
                "parse error: \"type\" must be a string".to_owned(),
                "parse error: \"type\" must be a string".to_owned(),
                "parse error: \"type\" must be a string".to_owned(),
                "parse error: \"type\" must be a string".to_owned(),
                "parse error: \"type\" must be a string".to_owned(),
            ]
        );
    }

    #[test]
    fn children_must_be_an_array() {
        assert_eq!(
            read_errs(r#"{"type":"Document","children":1}"#),
            vec![
                "JSON error: expected JSON value type Array but got Number at path '$.children', line 0, column 30 (data pos 30)".to_owned(),
                "JSON error: invalid type: integer `1`, expected a children array at line 1 column 32".to_owned(),
                "parse error: \"children\" must be an array".to_owned(),
                "parse error: \"children\" must be an array".to_owned(),
                "parse error: \"children\" must be an array".to_owned(),
                "parse error: \"children\" must be an array".to_owned(),
                "parse error: \"children\" must be an array".to_owned(),
            ]
        );
    }

    #[test]
    fn nodes_need_a_type() {
        assert_eq!(
            read_err(r#"{"type":"Document","children":[{"children":[]}]}"#),
            "parse error: node without a \"type\""
        );
    }

    #[test]
    fn headings_need_a_level() {
        assert_eq!(
            read_err(r#"{"type":"Document","children":[{"type":"Heading","children":[]}]}"#),
            "parse error: Heading without a \"level\""
        );
    }

    #[test]
    fn heading_level_must_be_one_to_nine() {
        for level in ["0", "10", "1.5", "-1"] {
            let json = format!(
                r#"{{"type":"Document","children":[{{"type":"Heading","level":{level}}}]}}"#
            );
            assert_eq!(
                read_err(&json),
                format!("parse error: heading level must be 1-9, found {level}")
            );
        }
    }

    #[test]
    fn deep_nesting_is_rejected() {
        let depth = 100;
        let mut json = String::from(r#"{"type":"Document","children":["#);
        for _ in 0..depth {
            json.push_str(r#"{"type":"Strong","children":["#);
        }
        for _ in 0..depth {
            json.push_str("]}");
        }
        json.push_str("]}");
        // Each node is two levels (object and array), so the 64th Strong hits the limit.
        let path = ".children[0]".repeat(64);
        assert_eq!(
            read_errs(&json),
            vec![
                format!("JSON error: maximum nesting depth 128 exceeded at path '${path}', line 0, column 1858 (data pos 1858)"),
                "JSON error: recursion limit exceeded at line 1 column 1858".to_owned(),
                "JSON error: maximum nesting depth 128 exceeded".to_owned(),
                "JSON error: maximum nesting depth 128 exceeded".to_owned(),
                "JSON error: maximum nesting depth 128 exceeded".to_owned(),
                "JSON error: maximum nesting depth 128 exceeded".to_owned(),
                "JSON error: maximum nesting depth 128 exceeded".to_owned(),
            ]
        );
    }
}

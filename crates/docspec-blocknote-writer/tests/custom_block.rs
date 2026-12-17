//! Integration tests for custom (schema-extension) blocks in `BlockNoteWriter`.

#![allow(clippy::expect_used)]

#[cfg(test)]
mod tests {
    use docspec_blocknote_writer::{BlockNoteWriter, CustomBlock};
    use docspec_core::{
        AttributeValue, Attributes, Event, EventSink as _, ListStyleType, StackTrackingSink,
    };
    use docspec_html_reader::HtmlReader;
    use docspec_test_utils::builders::{start_document, start_paragraph, text};

    const PLAIN_TEXT: &str = r#"{"type":"text","text":"Careful","styles":{}}"#;

    /// Writes `body` between `StartDocument` and `EndDocument` with the `alert`
    /// (inline content) and `pageBreak` (no content) custom blocks registered.
    fn write(body: Vec<Event>) -> String {
        let mut buf = Vec::new();
        let writer = BlockNoteWriter::new(&mut buf)
            .with_custom_block("alert", CustomBlock::inline("alert"))
            .with_custom_block("page-break", CustomBlock::without_content("pageBreak"));
        let mut sink = StackTrackingSink::new(writer);
        sink.handle_event(start_document()).expect("start document");
        for event in body {
            sink.handle_event(event).expect("body event");
        }
        sink.handle_event(Event::EndDocument).expect("end document");
        sink.finish().expect("finish");
        String::from_utf8(buf).expect("utf-8 output")
    }

    fn start_custom(name: &str) -> Event {
        Event::StartCustomBlock {
            attributes: Attributes::new(),
            id: None,
            name: name.to_string(),
        }
    }

    fn paragraph(content: &str) -> [Event; 3] {
        [start_paragraph(), text(content), Event::EndParagraph]
    }

    #[test]
    fn registered_block_emits_type_id_props_and_inline_content() {
        let mut attributes = Attributes::new();
        attributes.insert("open".to_string(), AttributeValue::Boolean(true));
        attributes.insert("priority".to_string(), AttributeValue::Integer(2));
        attributes.insert(
            "type".to_string(),
            AttributeValue::String("warning".to_string()),
        );
        let mut body = vec![Event::StartCustomBlock {
            attributes,
            id: Some("a1".to_string()),
            name: "alert".to_string(),
        }];
        body.extend(paragraph("Careful"));
        body.push(Event::EndCustomBlock);

        assert_eq!(
            write(body),
            format!(
                concat!(
                    r#"[{{"type":"alert","id":"a1","#,
                    r#""props":{{"open":true,"priority":2,"type":"warning"}},"#,
                    r#""content":[{}],"children":[]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }

    #[test]
    fn unregistered_block_is_transparent() {
        let mut body = vec![start_custom("unknown")];
        body.extend(paragraph("Careful"));
        body.push(Event::EndCustomBlock);

        assert_eq!(
            write(body),
            format!(r#"[{{"type":"paragraph","content":[{PLAIN_TEXT}],"children":[]}}]"#)
        );
    }

    #[test]
    fn block_without_content_emits_null_content_and_children_follow() {
        let mut body = vec![start_custom("page-break")];
        body.extend(paragraph("Careful"));
        body.push(Event::EndCustomBlock);

        assert_eq!(
            write(body),
            format!(
                concat!(
                    r#"[{{"type":"pageBreak","content":null,"children":[]}},"#,
                    r#"{{"type":"paragraph","content":[{}],"children":[]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }

    #[test]
    fn empty_inline_block_emits_empty_content() {
        assert_eq!(
            write(vec![start_custom("alert"), Event::EndCustomBlock]),
            r#"[{"type":"alert","content":[],"children":[]}]"#
        );
    }

    #[test]
    fn paragraphs_inside_inline_block_concatenate() {
        let mut body = vec![start_custom("alert")];
        body.extend(paragraph("Careful"));
        body.extend(paragraph("Careful"));
        body.push(Event::EndCustomBlock);
        body.extend(paragraph("Careful"));

        assert_eq!(
            write(body),
            format!(
                concat!(
                    r#"[{{"type":"alert","content":[{0},{0}],"children":[]}},"#,
                    r#"{{"type":"paragraph","content":[{0}],"children":[]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }

    #[test]
    fn block_child_ends_inline_block_and_rest_follows_as_siblings() {
        let mut body = vec![start_custom("alert")];
        body.extend(paragraph("Careful"));
        body.push(Event::StartHeading { id: None, level: 2 });
        body.push(text("Careful"));
        body.push(Event::EndHeading);
        body.extend(paragraph("Careful"));
        body.push(Event::EndCustomBlock);

        assert_eq!(
            write(body),
            format!(
                concat!(
                    r#"[{{"type":"alert","content":[{0}],"children":[]}},"#,
                    r#"{{"type":"heading","props":{{"level":2}},"content":[{0}],"children":[]}},"#,
                    r#"{{"type":"paragraph","content":[{0}],"children":[]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }

    #[test]
    fn nested_inline_block_becomes_sibling() {
        let mut body = vec![start_custom("alert")];
        body.extend(paragraph("Careful"));
        body.push(start_custom("alert"));
        body.extend(paragraph("Careful"));
        body.push(Event::EndCustomBlock);
        body.push(Event::EndCustomBlock);

        assert_eq!(
            write(body),
            format!(
                concat!(
                    r#"[{{"type":"alert","content":[{0}],"children":[]}},"#,
                    r#"{{"type":"alert","content":[{0}],"children":[]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }

    #[test]
    fn inline_block_inside_blockquote_is_a_child_of_the_quote() {
        let mut body = vec![Event::StartBlockQuote { id: None }, start_custom("alert")];
        body.extend(paragraph("Careful"));
        body.push(Event::EndCustomBlock);
        body.extend(paragraph("Careful"));
        body.push(Event::EndBlockQuote);

        assert_eq!(
            write(body),
            format!(
                concat!(
                    r#"[{{"type":"quote","content":[],"children":["#,
                    r#"{{"type":"alert","content":[{0}],"children":[]}},"#,
                    r#"{{"type":"paragraph","content":[{0}],"children":[]}}]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }

    #[test]
    fn inline_block_inside_list_item_is_a_child_of_the_item() {
        let mut body = vec![Event::StartUnorderedListItem {
            id: None,
            level: 0,
            style_type: ListStyleType::Disc,
        }];
        body.extend(paragraph("Careful"));
        body.push(start_custom("alert"));
        body.extend(paragraph("Careful"));
        body.push(Event::EndCustomBlock);
        body.push(Event::EndUnorderedListItem);

        assert_eq!(
            write(body),
            format!(
                concat!(
                    r#"[{{"type":"bulletListItem","content":[{0}],"children":["#,
                    r#"{{"type":"alert","content":[{0}],"children":[]}}]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }

    #[test]
    fn block_inside_table_cell_is_lifted_after_the_table() {
        let mut body = vec![
            Event::StartTable { id: None },
            Event::StartTableRow { id: None },
            Event::StartTableCell {
                colspan: None,
                id: None,
                rowspan: None,
            },
            start_custom("alert"),
        ];
        body.extend(paragraph("Careful"));
        body.extend([
            Event::EndCustomBlock,
            Event::EndTableCell,
            Event::EndTableRow,
            Event::EndTable,
        ]);

        assert_eq!(
            write(body),
            format!(
                concat!(
                    r#"[{{"type":"table","content":{{"type":"tableContent","columnWidths":[],"#,
                    r#""rows":[{{"cells":[{{"type":"tableCell","content":[]}}]}}]}},"children":[]}},"#,
                    r#"{{"type":"alert","content":[{}],"children":[]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }

    #[test]
    fn html_custom_element_converts_to_registered_block() {
        let reader = HtmlReader::from_str(r#"<x-alert type="warning">Careful</x-alert>"#)
            .with_custom_element("x-alert", "alert");
        let mut buf = Vec::new();
        let writer =
            BlockNoteWriter::new(&mut buf).with_custom_block("alert", CustomBlock::inline("alert"));
        docspec_core::pipe(reader, writer).expect("conversion");

        assert_eq!(
            String::from_utf8(buf).expect("utf-8 output"),
            format!(
                concat!(
                    r#"[{{"type":"alert","props":{{"type":"warning"}},"#,
                    r#""content":[{}],"children":[]}}]"#,
                ),
                PLAIN_TEXT
            )
        );
    }
}

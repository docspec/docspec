//! Integration tests for custom elements in `HtmlReader`.

#![allow(clippy::expect_used, clippy::panic)]

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use docspec_core::{AttributeValue, Attributes, Error, Event};
    use docspec_html_reader::HtmlReader;
    use docspec_test_utils::builders::{start_paragraph, text};

    /// Reads `input` with `<x-alert>` and `<x-note>` registered and returns the
    /// events between `StartDocument` and `EndDocument`.
    fn body_events(input: &str) -> Vec<Event> {
        let mut reader = HtmlReader::from_str(input)
            .with_custom_element("x-alert", "alert")
            .with_custom_element("X-Note", "note");
        let mut events = docspec_test_utils::collect_events(&mut reader);
        assert_eq!(events.pop(), Some(Event::EndDocument));
        assert_eq!(
            events.remove(0),
            Event::StartDocument {
                id: None,
                language: None,
                metadata: None,
            }
        );
        events
    }

    fn start_custom(name: &str) -> Event {
        Event::StartCustomBlock {
            attributes: Attributes::new(),
            id: None,
            name: name.to_string(),
        }
    }

    #[test]
    fn attributes_and_id_are_carried() {
        let mut attributes = Attributes::new();
        attributes.insert("open".to_string(), AttributeValue::String(String::new()));
        attributes.insert(
            "type".to_string(),
            AttributeValue::String("warning".to_string()),
        );
        assert_eq!(
            body_events(r#"<x-alert type="warning" id="a1" open></x-alert>"#),
            vec![
                Event::StartCustomBlock {
                    attributes,
                    id: Some("a1".to_string()),
                    name: "alert".to_string(),
                },
                Event::EndCustomBlock,
            ]
        );
    }

    #[test]
    fn direct_text_is_wrapped_in_a_paragraph() {
        assert_eq!(
            body_events("<x-alert>Careful</x-alert>"),
            vec![
                start_custom("alert"),
                start_paragraph(),
                text("Careful"),
                Event::EndParagraph,
                Event::EndCustomBlock,
            ]
        );
    }

    #[test]
    fn whitespace_between_children_opens_no_paragraph() {
        assert_eq!(
            body_events("<x-alert>\n  <p>one</p>\n  <p>two</p>\n</x-alert>"),
            vec![
                start_custom("alert"),
                start_paragraph(),
                text("one"),
                Event::EndParagraph,
                start_paragraph(),
                text("two"),
                Event::EndParagraph,
                Event::EndCustomBlock,
            ]
        );
    }

    #[test]
    fn custom_element_ends_the_open_paragraph() {
        assert_eq!(
            body_events("<p>before<x-alert>Careful</x-alert>"),
            vec![
                start_paragraph(),
                text("before"),
                Event::EndParagraph,
                start_custom("alert"),
                start_paragraph(),
                text("Careful"),
                Event::EndParagraph,
                Event::EndCustomBlock,
            ]
        );
    }

    #[test]
    fn tag_names_match_case_insensitively() {
        assert_eq!(
            body_events("<X-NOTE></X-NOTE>"),
            vec![start_custom("note"), Event::EndCustomBlock]
        );
    }

    #[test]
    fn outer_end_tag_closes_inner_custom_element() {
        assert_eq!(
            body_events("<x-alert><x-note>inner</x-alert><p>after</p>"),
            vec![
                start_custom("alert"),
                start_custom("note"),
                start_paragraph(),
                text("inner"),
                Event::EndParagraph,
                Event::EndCustomBlock,
                Event::EndCustomBlock,
                start_paragraph(),
                text("after"),
                Event::EndParagraph,
            ]
        );
    }

    #[test]
    fn unclosed_custom_elements_close_at_end_of_input() {
        assert_eq!(
            body_events("<x-alert><x-note>inner"),
            vec![
                start_custom("alert"),
                start_custom("note"),
                start_paragraph(),
                text("inner"),
                Event::EndParagraph,
                Event::EndCustomBlock,
                Event::EndCustomBlock,
            ]
        );
    }

    #[test]
    fn orphan_end_tag_is_ignored() {
        assert_eq!(body_events("</x-alert>"), vec![]);
    }

    #[test]
    fn unregistered_element_is_ignored() {
        assert_eq!(body_events("<x-other kind=\"a\">dropped</x-other>"), vec![]);
    }

    #[test]
    fn invalid_utf8_attribute_value_is_a_parse_error() {
        let mut reader = HtmlReader::from_reader(Cursor::new(b"<x-alert type=\"\xff\">".to_vec()))
            .expect("constructor")
            .with_custom_element("x-alert", "alert");
        let error = docspec_test_utils::try_collect_events(&mut reader).expect_err("parse error");
        let Error::Parse { message, position } = error else {
            panic!("expected Error::Parse, got {error:?}");
        };
        assert_eq!(
            message,
            "invalid UTF-8 in HTML attribute value: invalid utf-8 sequence of 1 bytes from index 0"
        );
        assert_eq!(position, None);
    }
}

//! Integration tests for `HtmlReader`.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

#[cfg(test)]
mod tests {
    use docspec_core::{Error, Event};
    use docspec_html_reader::{EventSource as _, HtmlReader};

    fn collect_events(input: &str) -> Vec<Event> {
        let mut reader = HtmlReader::from_str(input);
        docspec_test_utils::collect_events(&mut reader)
    }

    #[test]
    fn basic_paragraph() {
        let events = collect_events("<p>hello</p>");
        assert_eq!(
            events,
            vec![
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
            ]
        );
    }

    #[test]
    fn empty_paragraph() {
        let events = collect_events("<p></p>");
        assert_eq!(
            events,
            vec![
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn multiple_paragraphs() {
        let events = collect_events("<p>one</p><p>two</p>");
        assert_eq!(
            events,
            vec![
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
                    content: "one".to_string(),
                },
                Event::EndParagraph,
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::Text {
                    content: "two".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn whitespace_around_paragraphs() {
        // Leading/trailing whitespace text is outside any paragraph, so it is dropped
        let events = collect_events("  <p>x</p>  ");
        assert_eq!(
            events,
            vec![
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
                    content: "x".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn text_with_unknown_inline_tags() {
        // Text inside <strong> is preserved as separate Text events; formatting is dropped
        let events = collect_events("<p>hello <strong>bold</strong> world</p>");
        assert_eq!(
            events,
            vec![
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
                    content: "hello ".to_string(),
                },
                Event::Text {
                    content: "bold".to_string(),
                },
                Event::Text {
                    content: " world".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn utf8_multibyte() {
        let events = collect_events("<p>caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{f1}</p>");
        assert_eq!(
            events,
            vec![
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
                    content: "caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{f1}".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn entity_decoding() {
        // html5gum automatically decodes HTML entities
        let events = collect_events("<p>a &amp; b &lt; c</p>");
        assert_eq!(
            events,
            vec![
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
                    content: "a & b < c".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn unclosed_paragraph_autocloses() {
        // Unclosed <p> must produce EndParagraph before EndDocument
        let events = collect_events("<p>unclosed");
        assert_eq!(
            events,
            vec![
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
                    content: "unclosed".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn orphan_end_tag_ignored() {
        let events = collect_events("</p>");
        assert_eq!(
            events,
            vec![
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::EndDocument,
            ]
        );
    }

    fn start_paragraph() -> Event {
        Event::StartParagraph {
            alignment: None,
            id: None,
        }
    }

    fn text(content: &str) -> Event {
        Event::Text {
            content: content.to_string(),
        }
    }

    fn start_document() -> Event {
        Event::StartDocument {
            id: None,
            language: None,
            metadata: None,
        }
    }

    #[test]
    fn p_start_tag_closes_open_paragraph() {
        // `</p>` is optional in HTML: a `<p>` start tag closes the open one.
        assert_eq!(
            collect_events("<p>one<p>two</p>"),
            vec![
                start_document(),
                start_paragraph(),
                text("one"),
                Event::EndParagraph,
                start_paragraph(),
                text("two"),
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn nested_paragraph_closes_outer() {
        // Inner <p> closes the outer and opens its own; inner </p> closes it;
        // " tail" is then outside any paragraph and dropped like all such text;
        // the final </p> is an orphan.
        assert_eq!(
            collect_events("<p>outer <p>inner</p> tail</p>"),
            vec![
                start_document(),
                start_paragraph(),
                text("outer "),
                Event::EndParagraph,
                start_paragraph(),
                text("inner"),
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn self_closing_p_inside_paragraph_opens_new_paragraph() {
        // <p/> is a plain <p> start tag in HTML: it closes "a" and opens a
        // paragraph that holds "b"; the final </p> closes that one.
        assert_eq!(
            collect_events("<p>a<p/>b</p>"),
            vec![
                start_document(),
                start_paragraph(),
                text("a"),
                Event::EndParagraph,
                start_paragraph(),
                text("b"),
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn self_closing_p_keeps_following_text() {
        assert_eq!(
            collect_events("<p/>b"),
            vec![
                start_document(),
                start_paragraph(),
                text("b"),
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn trailing_p_start_tag_opens_empty_paragraph_closed_at_eof() {
        assert_eq!(
            collect_events("<p>a<p>"),
            vec![
                start_document(),
                start_paragraph(),
                text("a"),
                Event::EndParagraph,
                start_paragraph(),
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn text_outside_paragraph_dropped() {
        let events = collect_events("loose text");
        assert_eq!(
            events,
            vec![
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn comments_inside_paragraph_ignored() {
        // Comments produce no events; text before and after are separate Text events
        let events = collect_events("<p>before<!-- comment -->after</p>");
        assert_eq!(
            events,
            vec![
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
                    content: "before".to_string(),
                },
                Event::Text {
                    content: "after".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn doctype_before_paragraph_ignored() {
        let events = collect_events("<!DOCTYPE html><p>hi</p>");
        assert_eq!(
            events,
            vec![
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
                    content: "hi".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn attributes_on_p_ignored() {
        // HTML attributes on <p> are ignored; id comes from None, not from HTML attribute
        let events = collect_events(r#"<p class="foo" id="bar">x</p>"#);
        assert_eq!(
            events,
            vec![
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
                    content: "x".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn empty_input() {
        let events = collect_events("");
        assert_eq!(
            events,
            vec![
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn idempotent_after_eof() {
        let mut reader = HtmlReader::from_str("");
        // Drain to Ok(None)
        while reader.next_event().expect("no error").is_some() {}
        // Call twice more — must return Ok(None) both times
        assert_eq!(
            reader.next_event().expect("no error after eof"),
            None,
            "first call after eof should return None"
        );
        assert_eq!(
            reader.next_event().expect("no error after eof 2"),
            None,
            "second call after eof should return None"
        );
    }

    #[test]
    fn case_sensitivity_uppercase_p() {
        // html5gum normalizes tag names to lowercase, so <P>hi</P> is treated
        // identically to <p>hi</p> — no case-insensitive comparison needed.
        let events = collect_events("<P>hi</P>");
        assert_eq!(
            events,
            vec![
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
                    content: "hi".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn self_closing_p_slash() {
        // HTML ignores the self-closing flag on <p />: it opens a paragraph
        // that stays empty and is closed at EOF.
        let events = collect_events("<p />");
        assert_eq!(
            events,
            vec![
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::StartParagraph {
                    alignment: None,
                    id: None,
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn multiple_text_tokens_in_one_paragraph() {
        // Text before and after a comment produces two separate Text events (no coalescing)
        let events = collect_events("<p>first<!-- sep -->second</p>");
        assert_eq!(
            events,
            vec![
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
                    content: "first".to_string(),
                },
                Event::Text {
                    content: "second".to_string(),
                },
                Event::EndParagraph,
                Event::EndDocument,
            ]
        );
    }

    /// The events for one paragraph holding `texts`, in a whole document.
    fn one_paragraph(texts: &[&str]) -> Vec<Event> {
        let mut events = vec![
            Event::StartDocument {
                id: None,
                language: None,
                metadata: None,
            },
            Event::StartParagraph {
                alignment: None,
                id: None,
            },
        ];
        events.extend(texts.iter().map(|text| Event::Text {
            content: (*text).to_string(),
        }));
        events.extend([Event::EndParagraph, Event::EndDocument]);
        events
    }

    #[test]
    fn bare_less_than_in_text_is_kept() {
        // InvalidFirstCharacterOfTagName: browsers keep "<" as text.
        assert_eq!(
            collect_events("<p>if a < b then</p>"),
            one_paragraph(&["if a < b then"])
        );
    }

    #[test]
    fn character_reference_without_semicolon_is_decoded() {
        // MissingSemicolonAfterCharacterReference: browsers decode "&amp" anyway.
        assert_eq!(collect_events("<p>a &amp b</p>"), one_paragraph(&["a & b"]));
    }

    #[test]
    fn attributes_without_whitespace_are_recovered() {
        // MissingWhitespaceBetweenAttributes: the tag still opens a paragraph.
        assert_eq!(
            collect_events(r#"<p a="1"b="2">x</p>"#),
            one_paragraph(&["x"])
        );
    }

    #[test]
    fn lone_less_than_at_eof_is_text_outside_paragraph() {
        // EofBeforeTagName: "<" becomes text, which outside a <p> is dropped.
        assert_eq!(
            collect_events("<"),
            vec![
                Event::StartDocument {
                    id: None,
                    language: None,
                    metadata: None,
                },
                Event::EndDocument,
            ]
        );
    }

    #[test]
    fn from_reader_matches_from_str() {
        use std::io::Cursor;

        let input = "<p>hi</p>";
        let mut r1 = HtmlReader::from_str(input);
        let mut r2 = HtmlReader::from_reader(Cursor::new(input.as_bytes())).unwrap();
        let events1: Vec<_> = core::iter::from_fn(|| r1.next_event().unwrap()).collect();
        let events2: Vec<_> = core::iter::from_fn(|| r2.next_event().unwrap()).collect();
        assert_eq!(events1, events2);
    }

    #[test]
    fn from_reader_invalid_utf8_in_paragraph() {
        use std::io::Cursor;

        let mut reader = HtmlReader::from_reader(Cursor::new(b"<p>\xFF</p>")).unwrap();
        let mut found_error = false;
        loop {
            match reader.next_event() {
                Err(Error::Parse { .. }) => {
                    found_error = true;
                    break;
                }
                Err(e) => panic!("unexpected error: {e:?}"),
                Ok(None) => break,
                Ok(Some(_)) => {}
            }
        }
        assert!(found_error, "expected Error::Parse for invalid UTF-8");
    }

    #[test]
    fn styled_input_emits_no_start_text_style() {
        let events = collect_events("<b>bold</b>");
        let has_style = events
            .iter()
            .any(|e| matches!(e, Event::StartTextStyle { .. }));
        assert!(
            !has_style,
            "HTML reader must not emit StartTextStyle events"
        );
    }
}

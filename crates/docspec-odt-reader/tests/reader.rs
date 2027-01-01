//! Integration tests for `OdtReader`.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::tests_outside_test_module,
    clippy::unwrap_used
)]

use std::io::{Cursor, Write as _};

use docspec_core::{Error, Event, EventSource as _, ListStyleType};
use docspec_odt_reader::OdtReader;
use docspec_test_utils::{
    collect_events, synth_docx_with_entries, synth_odt, try_collect_events, CompressionMethod,
};

fn content_xml(body: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"<office:document-content"#,
            r#" xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0""#,
            r#" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0""#,
            r#" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0""#,
            r#" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0""#,
            r#" xmlns:xlink="http://www.w3.org/1999/xlink">"#,
            r#"<office:body><office:text>{}</office:text></office:body>"#,
            r#"</office:document-content>"#
        ),
        body
    )
}

fn reader(body: &str) -> OdtReader {
    OdtReader::from_reader(Cursor::new(synth_odt(&content_xml(body)))).unwrap()
}

/// The events between `StartDocument` and `EndDocument` for `body`.
fn body_events(body: &str) -> Vec<Event> {
    let mut events = collect_events(&mut reader(body));
    assert_eq!(events.remove(0), start_document(), "first event");
    assert_eq!(events.pop(), Some(Event::EndDocument), "last event");
    events
}

/// The message of the parse error reading `body` fails with.
fn parse_error(body: &str) -> String {
    match try_collect_events(&mut reader(body)) {
        Err(Error::Parse {
            message,
            position: None,
        }) => message,
        other => panic!("expected a parse error, got {other:?}"),
    }
}

fn start_document() -> Event {
    Event::StartDocument {
        id: None,
        language: None,
        metadata: None,
    }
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

fn start_link(href: &str, title: Option<&str>) -> Event {
    Event::StartLink {
        href: href.to_string(),
        id: None,
        title: title.map(str::to_string),
    }
}

fn start_item(level: u32) -> Event {
    Event::StartUnorderedListItem {
        id: None,
        level,
        style_type: ListStyleType::Disc,
    }
}

/// `inner` wrapped in a list item at `level`.
fn item(level: u32, inner: Vec<Event>) -> Vec<Event> {
    [
        vec![start_item(level)],
        inner,
        vec![Event::EndUnorderedListItem],
    ]
    .concat()
}

fn paragraph(content: &str) -> Vec<Event> {
    vec![start_paragraph(), text(content), Event::EndParagraph]
}

fn heading(level: u8, content: &str) -> Vec<Event> {
    vec![
        Event::StartHeading { id: None, level },
        text(content),
        Event::EndHeading,
    ]
}

fn odt_file(bytes: &[u8]) -> tempfile::NamedTempFile {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(bytes).unwrap();
    file
}

#[test]
fn empty_body_is_an_empty_document() {
    assert_eq!(
        collect_events(&mut reader("")),
        vec![start_document(), Event::EndDocument]
    );
}

#[test]
fn paragraphs_are_emitted_in_order() {
    assert_eq!(
        body_events("<text:p>one</text:p><text:p>two</text:p>"),
        [paragraph("one"), paragraph("two")].concat()
    );
}

#[test]
fn empty_paragraphs_have_no_text() {
    assert_eq!(
        body_events("<text:p/><text:p></text:p>"),
        vec![
            start_paragraph(),
            Event::EndParagraph,
            start_paragraph(),
            Event::EndParagraph,
        ]
    );
}

#[test]
fn spans_are_transparent_and_links_carry_their_target() {
    assert_eq!(
        body_events(concat!(
            r#"<text:p>a<text:span text:style-name="T1">b</text:span>"#,
            r#"<text:a xlink:href="https://example.com/"><text:span>c</text:span></text:a>d</text:p>"#
        )),
        vec![
            start_paragraph(),
            text("a"),
            text("b"),
            start_link("https://example.com/", None),
            text("c"),
            Event::EndLink,
            text("d"),
            Event::EndParagraph,
        ]
    );
}

#[test]
fn link_title_is_read() {
    assert_eq!(
        body_events(r#"<text:p><text:a xlink:href="x" office:title="T">c</text:a></text:p>"#),
        vec![
            start_paragraph(),
            start_link("x", Some("T")),
            text("c"),
            Event::EndLink,
            Event::EndParagraph,
        ]
    );
}

#[test]
fn link_without_target_is_transparent() {
    assert_eq!(
        body_events(r#"<text:p><text:a office:title="T">c</text:a></text:p>"#),
        paragraph("c")
    );
}

#[test]
fn link_inside_a_link_is_transparent() {
    assert_eq!(
        body_events(concat!(
            r#"<text:p><text:a xlink:href="x">a<text:span>"#,
            r#"<text:a xlink:href="y">b</text:a><text:a>c</text:a>d</text:span>e</text:a>f</text:p>"#
        )),
        vec![
            start_paragraph(),
            start_link("x", None),
            text("a"),
            text("b"),
            text("c"),
            text("d"),
            text("e"),
            Event::EndLink,
            text("f"),
            Event::EndParagraph,
        ]
    );
}

#[test]
fn link_outside_a_block_is_dropped() {
    assert_eq!(
        body_events(r#"<text:a xlink:href="x"><text:p>c</text:p></text:a>"#),
        paragraph("c")
    );
}

#[test]
fn unclosed_link_is_a_parse_error() {
    assert_eq!(
        parse_error(r#"<text:p><text:a xlink:href="x">c</text:p></text:a>"#),
        "malformed content.xml: link not closed before its block ends"
    );
}

#[test]
fn malformed_link_attribute_is_a_parse_error() {
    assert_eq!(
        parse_error(r#"<text:p><text:a xlink:href="&bogus;">c</text:a></text:p>"#),
        "malformed content.xml: at 1..6: unrecognized entity `bogus`"
    );
}

#[test]
fn space_elements_expand_to_their_count() {
    assert_eq!(
        body_events(r#"<text:p>a<text:s/>b<text:s text:c="3"/>c<text:s text:c="0"/>d</text:p>"#),
        vec![
            start_paragraph(),
            text("a"),
            text(" "),
            text("b"),
            text("   "),
            text("c"),
            text("d"),
            Event::EndParagraph,
        ]
    );
}

#[test]
fn tabs_and_line_breaks_are_emitted() {
    assert_eq!(
        body_events("<text:p>a<text:tab/>b<text:line-break/>c</text:p>"),
        vec![
            start_paragraph(),
            text("a"),
            text("\t"),
            text("b"),
            Event::LineBreak,
            text("c"),
            Event::EndParagraph,
        ]
    );
}

#[test]
fn references_and_cdata_become_text() {
    assert_eq!(
        body_events("<text:p>a&amp;b&#x41;<![CDATA[<c>]]></text:p>"),
        vec![
            start_paragraph(),
            text("a"),
            text("&"),
            text("b"),
            text("A"),
            text("<c>"),
            Event::EndParagraph,
        ]
    );
}

#[test]
fn paragraphs_in_tables_and_sections_are_flattened() {
    assert_eq!(
        body_events(concat!(
            "<table:table><table:table-row><table:table-cell><text:p>cell</text:p>",
            "</table:table-cell></table:table-row></table:table>",
            "<text:section><text:p>section</text:p></text:section>"
        )),
        [paragraph("cell"), paragraph("section")].concat()
    );
}

#[test]
fn list_items_wrap_their_paragraphs() {
    assert_eq!(
        body_events(concat!(
            "<text:list><text:list-item><text:p>a</text:p></text:list-item>",
            "<text:list-item><text:p>b</text:p></text:list-item></text:list><text:p>c</text:p>"
        )),
        [
            item(0, paragraph("a")),
            item(0, paragraph("b")),
            paragraph("c")
        ]
        .concat()
    );
}

#[test]
fn nested_lists_carry_their_level() {
    assert_eq!(
        body_events(concat!(
            "<text:list><text:list-item><text:p>a</text:p>",
            "<text:list><text:list-item><text:p>b</text:p>",
            "<text:list><text:list-item><text:p>c</text:p></text:list-item></text:list>",
            "</text:list-item></text:list>",
            "<text:p>a2</text:p></text:list-item>",
            "<text:list-item><text:p>d</text:p></text:list-item></text:list>"
        )),
        [
            item(
                0,
                [
                    paragraph("a"),
                    item(1, [paragraph("b"), item(2, paragraph("c"))].concat()),
                    paragraph("a2"),
                ]
                .concat()
            ),
            item(0, paragraph("d")),
        ]
        .concat()
    );
}

#[test]
fn list_header_is_transparent() {
    assert_eq!(
        body_events(concat!(
            "<text:list><text:list-header><text:p>h</text:p></text:list-header>",
            "<text:list-item><text:p>a</text:p></text:list-item></text:list>"
        )),
        [paragraph("h"), item(0, paragraph("a"))].concat()
    );
}

#[test]
fn list_inside_a_paragraph_is_dropped() {
    assert_eq!(
        body_events(concat!(
            "<text:p>a<text:list><text:list-item><text:p>b</text:p></text:list-item>",
            "</text:list>c</text:p>"
        )),
        vec![start_paragraph(), text("a"), text("c"), Event::EndParagraph]
    );
}

#[test]
fn list_item_closed_inside_a_paragraph_is_a_parse_error() {
    assert_eq!(
        parse_error("<text:list><text:list-item><text:p>a</text:list-item></text:p></text:list>"),
        "malformed content.xml: list item closed before its block ends"
    );
}

#[test]
fn unclosed_list_item_at_eof_is_a_parse_error() {
    assert_eq!(
        parse_error("<text:list><text:list-item><text:p>a</text:p></text:list></text:list>"),
        "malformed content.xml: unexpected end of file"
    );
}

#[test]
fn block_closed_by_the_other_block_tag_is_a_parse_error() {
    for body in [
        "<text:p>x</text:h><text:p>y</text:p>",
        "<text:h>x</text:p><text:p>y</text:p>",
    ] {
        assert_eq!(
            parse_error(body),
            "malformed content.xml: block closed by a mismatched tag",
            "{body}"
        );
    }
}

#[test]
fn block_left_open_by_a_stray_close_tag_is_a_parse_error() {
    assert_eq!(
        parse_error("<text:p>x</text:section>"),
        "malformed content.xml: unexpected end of file"
    );
}

#[test]
fn end_list_item_without_start_is_ignored() {
    assert_eq!(
        body_events("<text:section><text:p>a</text:p></text:list-item>"),
        paragraph("a")
    );
}

#[test]
fn text_outside_a_block_is_dropped() {
    assert_eq!(
        body_events("stray &amp; <![CDATA[more]]><text:p>body</text:p>"),
        paragraph("body")
    );
}

#[test]
fn headings_carry_their_outline_level() {
    assert_eq!(
        body_events(concat!(
            r#"<text:h text:outline-level="1">one</text:h>"#,
            r#"<text:p>body</text:p>"#,
            r#"<text:h text:outline-level="3">three</text:h>"#,
            r#"<text:h>default</text:h>"#,
            r#"<text:h text:outline-level="10">ten</text:h>"#
        )),
        [
            heading(1, "one"),
            paragraph("body"),
            heading(3, "three"),
            heading(1, "default"),
            heading(9, "ten"),
        ]
        .concat()
    );
}

#[test]
fn outline_levels_above_nine_are_clamped() {
    for level in ["200", "255"] {
        assert_eq!(
            body_events(&format!(
                r#"<text:h text:outline-level="{level}">big</text:h>"#
            )),
            heading(9, "big")
        );
    }
}

#[test]
fn heading_inline_content_is_read_like_a_paragraph() {
    assert_eq!(
        body_events(concat!(
            r#"<text:h text:outline-level="2"><text:bookmark-start text:name="x"/>a"#,
            r#"<text:span>b</text:span><text:a xlink:href="x">c</text:a><text:s text:c="2"/>"#,
            r#"<text:tab/>&amp;<text:line-break/><text:note><text:note-body>"#,
            r#"<text:p>footnote</text:p></text:note-body></text:note>d</text:h>"#
        )),
        vec![
            Event::StartHeading { id: None, level: 2 },
            text("a"),
            text("b"),
            start_link("x", None),
            text("c"),
            Event::EndLink,
            text("  "),
            text("\t"),
            text("&"),
            Event::LineBreak,
            text("d"),
            Event::EndHeading,
        ]
    );
}

#[test]
fn headings_in_list_items_stay_inside() {
    assert_eq!(
        body_events(concat!(
            r#"<text:list><text:list-item><text:h text:outline-level="2">numbered</text:h>"#,
            r#"</text:list-item></text:list>"#
        )),
        item(0, heading(2, "numbered"))
    );
}

#[test]
fn blocks_do_not_nest() {
    assert_eq!(
        body_events(concat!(
            r#"<text:p>a<draw:frame><draw:text-box><text:h text:outline-level="1">boxed</text:h>"#,
            r#"</draw:text-box></draw:frame>b</text:p>"#,
            r#"<text:h>c<text:p>inner</text:p>d</text:h>"#
        )),
        [
            vec![start_paragraph(), text("a"), text("b"), Event::EndParagraph],
            vec![
                Event::StartHeading { id: None, level: 1 },
                text("c"),
                text("d"),
                Event::EndHeading,
            ],
        ]
        .concat()
    );
}

#[test]
fn attributes_match_any_prefix_bound_to_the_text_namespace() {
    let bytes = synth_odt(concat!(
        r#"<office:document-content"#,
        r#" xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0""#,
        r#" xmlns:t="urn:oasis:names:tc:opendocument:xmlns:text:1.0">"#,
        r#"<office:body><office:text>"#,
        r#"<t:h t:outline-level="2">a</t:h><t:p>b<t:s t:c="3"/>c</t:p>"#,
        r#"</office:text></office:body></office:document-content>"#
    ));
    let events = collect_events(&mut OdtReader::from_reader(Cursor::new(bytes)).unwrap());
    assert_eq!(
        events,
        [
            vec![start_document()],
            heading(2, "a"),
            vec![
                start_paragraph(),
                text("b"),
                text("   "),
                text("c"),
                Event::EndParagraph,
                Event::EndDocument,
            ],
        ]
        .concat()
    );
}

#[test]
fn invalid_outline_level_is_a_parse_error() {
    for level in ["0", "x", "300"] {
        assert_eq!(
            parse_error(&format!(
                r#"<text:h text:outline-level="{level}">a</text:h>"#
            )),
            "malformed content.xml: invalid text:outline-level"
        );
    }
}

#[test]
fn eof_inside_a_heading_is_a_parse_error() {
    let bytes = synth_odt("<text:h>unfinished");
    let mut reader = OdtReader::from_reader(Cursor::new(bytes)).unwrap();
    let Err(Error::Parse { message, position }) = try_collect_events(&mut reader) else {
        panic!("expected a parse error");
    };
    assert_eq!(message, "malformed content.xml: unexpected end of file");
    assert_eq!(position, None);
}

#[test]
fn tracked_changes_are_dropped() {
    assert_eq!(
        body_events(concat!(
            r#"<text:tracked-changes><text:changed-region><text:deletion>"#,
            r#"<text:p>deleted &amp; gone</text:p></text:deletion></text:changed-region>"#,
            r#"</text:tracked-changes><text:p>kept</text:p>"#
        )),
        paragraph("kept")
    );
}

#[test]
fn notes_and_frames_inside_a_paragraph_are_dropped() {
    assert_eq!(
        body_events(concat!(
            r#"<text:p>a<text:note><text:note-citation>1</text:note-citation>"#,
            r#"<text:note-body><text:p>footnote</text:p></text:note-body></text:note>"#,
            r#"<draw:frame><draw:text-box><text:p>boxed</text:p></draw:text-box></draw:frame>"#,
            r#"b</text:p>"#
        )),
        vec![start_paragraph(), text("a"), text("b"), Event::EndParagraph]
    );
}

#[test]
fn text_namespace_elements_keep_their_text() {
    assert_eq!(
        body_events(concat!(
            r#"<text:p>see <text:sequence text:name="Figure">3</text:sequence>, page "#,
            r#"<text:page-number>2</text:page-number> on <text:date>1 Jan</text:date></text:p>"#
        )),
        vec![
            start_paragraph(),
            text("see "),
            text("3"),
            text(", page "),
            text("2"),
            text(" on "),
            text("1 Jan"),
            Event::EndParagraph,
        ]
    );
}

#[test]
fn nested_text_namespace_elements_are_transparent() {
    assert_eq!(
        body_events(concat!(
            r#"<text:h><text:meta><text:span>by <text:author-name>Ann</text:author-name>"#,
            r#"</text:span></text:meta></text:h>"#
        )),
        vec![
            Event::StartHeading { id: None, level: 1 },
            text("by "),
            text("Ann"),
            Event::EndHeading,
        ]
    );
}

#[test]
fn text_elements_match_any_prefix_bound_to_the_text_namespace() {
    let bytes = synth_odt(concat!(
        r#"<office:document-content"#,
        r#" xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0""#,
        r#" xmlns:t="urn:oasis:names:tc:opendocument:xmlns:text:1.0">"#,
        r#"<office:body><office:text><t:p>a<t:date>b</t:date></t:p>"#,
        r#"</office:text></office:body></office:document-content>"#
    ));
    let events = collect_events(&mut OdtReader::from_reader(Cursor::new(bytes)).unwrap());
    assert_eq!(
        events,
        [
            vec![start_document()],
            vec![start_paragraph(), text("a"), text("b"), Event::EndParagraph],
            vec![Event::EndDocument]
        ]
        .concat()
    );
}

#[test]
fn text_prefix_bound_to_another_namespace_is_dropped() {
    assert_eq!(
        body_events(
            r#"<text:p>a<text:date xmlns:text="urn:example:other">b</text:date>c</text:p>"#
        ),
        vec![start_paragraph(), text("a"), text("c"), Event::EndParagraph]
    );
}

#[test]
fn annotations_inside_a_paragraph_are_dropped() {
    assert_eq!(
        body_events(concat!(
            r#"<text:p>a<office:annotation><dc:creator>x</dc:creator>"#,
            r#"<text:p>comment</text:p></office:annotation>b</text:p>"#
        )),
        vec![start_paragraph(), text("a"), text("b"), Event::EndParagraph]
    );
}

#[test]
fn stays_exhausted_after_end() {
    let mut reader = reader("<text:p>a</text:p>");
    let _ = collect_events(&mut reader);
    assert_eq!(reader.next_event().unwrap(), None);
}

#[test]
fn debug_names_the_reader() {
    assert_eq!(
        format!("{:?}", reader("")),
        "OdtReader { phase: NotStarted, .. }"
    );
}

#[test]
fn from_path_matches_from_reader() {
    let bytes = synth_odt(&content_xml("<text:p>one</text:p><text:p>two</text:p>"));
    let file = odt_file(&bytes);
    let from_path = collect_events(&mut OdtReader::from_path(file.path()).unwrap());
    let from_reader = collect_events(&mut OdtReader::from_reader(Cursor::new(bytes)).unwrap());
    assert_eq!(from_path, from_reader);
    assert_eq!(
        from_path,
        [
            vec![start_document()],
            paragraph("one"),
            paragraph("two"),
            vec![Event::EndDocument],
        ]
        .concat()
    );
}

#[test]
fn from_reader_rejects_non_zip_input() {
    let Err(Error::Parse { message, position }) = OdtReader::from_reader(Cursor::new(b"anything"))
    else {
        panic!("expected a parse error");
    };
    assert_eq!(message, "not a valid ZIP archive");
    assert_eq!(position, None);
}

#[test]
fn from_reader_requires_content_xml() {
    let bytes = synth_docx_with_entries(&[("mimetype", CompressionMethod::Stored, b"x")]);
    let Err(Error::Parse { message, position }) = OdtReader::from_reader(Cursor::new(bytes)) else {
        panic!("expected a parse error");
    };
    assert_eq!(message, "malformed content.xml: entry is missing");
    assert_eq!(position, None);
}

#[test]
fn from_path_missing_file_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let Err(Error::Io { source }) = OdtReader::from_path(dir.path().join("missing.odt")) else {
        panic!("expected an I/O error");
    };
    assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn from_path_directory_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let Err(Error::Io { source }) = OdtReader::from_path(dir.path()) else {
        panic!("expected an I/O error");
    };
    assert_eq!(source.kind(), std::io::ErrorKind::IsADirectory);
}

#[test]
fn from_path_corrupt_stream_is_an_io_error() {
    let mut bytes = synth_docx_with_entries(&[(
        "content.xml",
        CompressionMethod::Deflated,
        content_xml("<text:p>one</text:p>").as_bytes(),
    )]);
    // The entry's data follows its 30-byte local header and 11-byte name; a
    // deflate stream cannot start with the reserved block type 0b11.
    bytes[41] = 0xFF;
    let file = odt_file(&bytes);
    let mut reader = OdtReader::from_path(file.path()).unwrap();
    let Err(Error::Io { source }) = try_collect_events(&mut reader) else {
        panic!("expected an I/O error");
    };
    assert_eq!(source.kind(), std::io::ErrorKind::InvalidInput);
}

#[test]
fn eof_inside_a_paragraph_is_a_parse_error() {
    let bytes = synth_odt("<text:p>unfinished");
    let mut reader = OdtReader::from_reader(Cursor::new(bytes)).unwrap();
    let Err(Error::Parse { message, position }) = try_collect_events(&mut reader) else {
        panic!("expected a parse error");
    };
    assert_eq!(message, "malformed content.xml: unexpected end of file");
    assert_eq!(position, None);
}

#[test]
fn truncated_content_is_a_parse_error() {
    for content in [
        "",
        "<?xml version=\"1.0\"?>",
        "plain text",
        "<office:document-content><office:body>",
        "<office:text><text:p>one</text:p>",
    ] {
        let mut reader = OdtReader::from_reader(Cursor::new(synth_odt(content))).unwrap();
        let Err(Error::Parse { message, position }) = try_collect_events(&mut reader) else {
            panic!("expected a parse error for {content:?}");
        };
        assert_eq!(
            message, "malformed content.xml: unexpected end of file",
            "{content:?}"
        );
        assert_eq!(position, None, "{content:?}");
    }
}

#[test]
fn malformed_xml_is_a_parse_error() {
    assert_eq!(
        parse_error("<text:p>a<!-x</text:p>"),
        "malformed content.xml: syntax error: comment not closed: `-->` not found before end of input"
    );
}

#[test]
fn invalid_space_count_is_a_parse_error() {
    assert_eq!(
        parse_error(r#"<text:p><text:s text:c="many"/></text:p>"#),
        "malformed content.xml: invalid text:c"
    );
    assert_eq!(
        parse_error(r#"<text:p><text:s text:c="70000"/></text:p>"#),
        "malformed content.xml: invalid text:c"
    );
}

#[test]
fn malformed_space_attribute_is_a_parse_error() {
    assert_eq!(
        parse_error("<text:p><text:s text:c=3/></text:p>"),
        "malformed content.xml: position 14: attribute value must be enclosed in `\"` or `'`"
    );
}

#[test]
fn unknown_entity_is_a_parse_error() {
    assert_eq!(
        parse_error("<text:p>&nope;</text:p>"),
        "malformed content.xml: at 1..5: unrecognized entity `nope`"
    );
}

#[test]
fn invalid_utf8_is_a_parse_error() {
    for body in [
        &b"<text:p>\xFF</text:p>"[..],
        b"<text:p><![CDATA[\xFF]]></text:p>",
        b"<text:p>&\xFF;</text:p>",
    ] {
        let bytes = synth_docx_with_entries(&[("content.xml", CompressionMethod::Stored, body)]);
        let mut reader = OdtReader::from_reader(Cursor::new(bytes)).unwrap();
        let Err(Error::Parse { message, position }) = try_collect_events(&mut reader) else {
            panic!("expected a parse error");
        };
        assert_eq!(
            message,
            "malformed content.xml: cannot decode input using UTF-8: invalid utf-8 sequence of 1 bytes from index 0"
        );
        assert_eq!(position, None);
    }
}

#[test]
fn reads_a_document_saved_by_libreoffice() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/odt/docspec/paragraphs.odt"
    );
    let from_path = collect_events(&mut OdtReader::from_path(path).unwrap());
    let bytes = std::fs::read(path).unwrap();
    let from_reader = collect_events(&mut OdtReader::from_reader(Cursor::new(bytes)).unwrap());
    assert_eq!(from_path, from_reader);
    assert_eq!(
        from_path,
        [
            vec![start_document()],
            paragraph("Heading"),
            vec![
                start_paragraph(),
                text("First paragraph with "),
                text("bold"),
                text(" and "),
                start_link("https://example.com/", None),
                text("a link"),
                Event::EndLink,
                text("."),
                Event::EndParagraph,
                start_paragraph(),
                text("Second paragraph "),
                text("&"),
                text(" an ampersand."),
                Event::LineBreak,
                text("After a line break."),
                Event::EndParagraph,
            ],
            item(0, paragraph("List item")),
            paragraph("Cell"),
            paragraph("Last paragraph."),
            vec![Event::EndDocument],
        ]
        .concat()
    );
}

#[test]
fn reads_headings_saved_by_libreoffice() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/odt/docspec/headings.odt"
    );
    let from_path = collect_events(&mut OdtReader::from_path(path).unwrap());
    let bytes = std::fs::read(path).unwrap();
    let from_reader = collect_events(&mut OdtReader::from_reader(Cursor::new(bytes)).unwrap());
    assert_eq!(from_path, from_reader);
    assert_eq!(
        from_path,
        [
            vec![start_document()],
            heading(1, "Title"),
            paragraph("Intro paragraph."),
            vec![
                Event::StartHeading { id: None, level: 2 },
                text("Section with "),
                text("emphasis"),
                Event::EndHeading,
            ],
            paragraph("Body paragraph."),
            heading(3, "Subsection"),
            paragraph("Last paragraph."),
            vec![Event::EndDocument],
        ]
        .concat()
    );
}

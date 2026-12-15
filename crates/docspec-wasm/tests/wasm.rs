//! Tests.

#[cfg(test)]
mod tests {
    use docspec_test_utils::{assert_json_eq, synth_docx, synth_odt};
    use docspec_wasm::convert_bytes;
    use serde_json::{json, Value};

    const DOCX_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

    /// The output as text, or the error message.
    fn run(input: &[u8], from: &str, to: &str) -> Result<String, String> {
        convert_bytes(input.to_vec(), from, to)
            .map(|output| String::from_utf8_lossy(&output).into_owned())
            .map_err(|error| error.to_string())
    }

    fn text(input: &[u8], from: &str, to: &str) -> String {
        run(input, from, to).unwrap_or_else(|error| error)
    }

    fn paragraph(content: &str) -> Value {
        json!({
            "type": "paragraph",
            "content": [{"type": "text", "text": content, "styles": {}}],
            "children": []
        })
    }

    #[test]
    fn markdown_heading_and_paragraph_to_blocknote() {
        assert_json_eq(
            &text(b"# Hello\n\nWorld", "markdown", "blocknote"),
            json!([
                {
                    "type": "heading",
                    "props": {"level": 1},
                    "content": [{"type": "text", "text": "Hello", "styles": {}}],
                    "children": []
                },
                paragraph("World")
            ]),
        );
    }

    #[test]
    fn markdown_bold_and_italic_to_blocknote() {
        assert_json_eq(
            &text(b"**bold** and *italic*", "markdown", "blocknote"),
            json!([
                {
                    "type": "paragraph",
                    "content": [
                        {"type": "text", "text": "bold", "styles": {"bold": true}},
                        {"type": "text", "text": " and ", "styles": {}},
                        {"type": "text", "text": "italic", "styles": {"italic": true}}
                    ],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn empty_markdown_to_blocknote() {
        assert_json_eq(&text(b"", "markdown", "blocknote"), json!([]));
    }

    #[test]
    fn docx_to_blocknote_drops_the_empty_paragraph() {
        let docx = synth_docx(
            DOCX_RELS,
            r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Hello</w:t></w:r></w:p><w:p/></w:body></w:document>"#,
        );
        assert_json_eq(
            &text(&docx, "docx", "blocknote"),
            json!([paragraph("Hello")]),
        );
    }

    #[test]
    fn odt_to_blocknote() {
        let odt = synth_odt("<office:text><text:p>hello</text:p></office:text>");
        assert_json_eq(&text(&odt, "odt", "blocknote"), json!([paragraph("hello")]));
    }

    #[test]
    fn html_to_markdown() {
        assert_eq!(text(b"<p>Hi</p>", "html", "markdown"), "Hi\n\n");
    }

    #[test]
    fn unknown_input_format_is_an_error() {
        assert_eq!(
            run(b"x", "pdf", "blocknote"),
            Err("unsupported input format: \"pdf\"".to_owned())
        );
    }

    #[test]
    fn unknown_output_format_is_an_error() {
        assert_eq!(
            run(b"x", "markdown", "tiptap"),
            Err("unsupported output format: \"tiptap\"".to_owned())
        );
    }

    #[test]
    fn unknown_output_format_is_reported_before_a_bad_document() {
        assert_eq!(
            run(b"not a zip", "docx", "tiptap"),
            Err("unsupported output format: \"tiptap\"".to_owned())
        );
    }

    #[test]
    fn unknown_input_format_is_reported_before_an_unknown_output_format() {
        assert_eq!(
            run(b"x", "pdf", "tiptap"),
            Err("unsupported input format: \"pdf\"".to_owned())
        );
    }

    #[test]
    fn docx_that_is_not_a_zip_is_an_error() {
        assert_eq!(
            run(b"not a zip", "docx", "blocknote"),
            Err("parse error: not a valid ZIP archive".to_owned())
        );
    }
}

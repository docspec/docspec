//! Integration tests for the `docspec` CLI binary.

#![allow(
    clippy::arbitrary_source_item_ordering,
    clippy::expect_used,
    clippy::unwrap_used
)]

use std::io::Write as _;

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt as _;
use predicates::str::contains;
use tempfile::NamedTempFile;

use serde_json::json;

use docspec_test_utils::{assert_json_eq, synth_docx, synth_docx_with_image_png, synth_odt};

fn docspec_cmd() -> Command {
    let result = Command::cargo_bin("docspec");
    assert!(
        result.is_ok(),
        "docspec binary should be built for integration tests: {:?}",
        result.as_ref().err()
    );
    result.unwrap_or_else(|_| std::process::abort())
}

fn markdown_tempfile(content: &[u8], suffix: &str) -> NamedTempFile {
    let result = tempfile::Builder::new().suffix(suffix).tempfile();
    assert!(
        result.is_ok(),
        "test tempfile should be created: {:?}",
        result.as_ref().err()
    );
    let mut file = result.unwrap_or_else(|_| std::process::abort());

    let write_result = file.write_all(content);
    assert!(
        write_result.is_ok(),
        "test tempfile content should be written: {:?}",
        write_result.err()
    );
    file
}

fn empty_tempfile(suffix: &str) -> NamedTempFile {
    let result = tempfile::Builder::new().suffix(suffix).tempfile();
    assert!(
        result.is_ok(),
        "test tempfile should be created: {:?}",
        result.as_ref().err()
    );
    result.unwrap_or_else(|_| std::process::abort())
}

fn read_output(path: &std::path::Path) -> String {
    let result = std::fs::read_to_string(path);
    assert!(
        result.is_ok(),
        "CLI output file should be readable: {:?}",
        result.as_ref().err()
    );
    result.unwrap_or_else(|_| std::process::abort())
}

const SIMPLE_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

fn find_image_node(value: &serde_json::Value) -> Option<&serde_json::Value> {
    match value {
        serde_json::Value::Array(arr) => arr.iter().find_map(find_image_node),
        serde_json::Value::Object(obj) => {
            if obj.get("type").and_then(|t| t.as_str()) == Some("image") {
                Some(value)
            } else {
                obj.values().find_map(find_image_node)
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_detect_from_extension() {
        let input = markdown_tempfile(b"# Auto Detected\n", ".md");
        let output = empty_tempfile(".json");
        let output_path = output.path().to_path_buf();

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["-o", output_path.to_str().unwrap_or("")])
            .assert()
            .success();

        assert_json_eq(
            &read_output(&output_path),
            json!([
                {
                    "type": "heading",
                    "props": {"level": 1},
                    "content": [{"type": "text", "text": "Auto Detected", "styles": {}}],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn color_always_flag_enables_ansi() {
        docspec_cmd()
            .args([
                "convert",
                "--color",
                "always",
                "/tmp/nonexistent-docspec-test-file-xyz.md",
                "-t",
                "blocknote",
            ])
            .assert()
            .code(66)
            // Only the ANSI prefix is DocSpec's; the OS supplies the message tail.
            .stderr(contains("\x1b["));
    }

    #[test]
    fn color_never_flag_disables_ansi() {
        docspec_cmd()
            .args([
                "convert",
                "--color",
                "never",
                "/tmp/nonexistent-docspec-test-file-xyz.md",
                "-t",
                "blocknote",
            ])
            .assert()
            .code(66)
            // Only the absence of ANSI is DocSpec's; the OS supplies the message tail.
            .stderr(contains("\x1b[").not());
    }

    #[test]
    fn convert_markdown_file_to_json_file() {
        let input = markdown_tempfile(b"# Hello World\n\nSome paragraph text.\n", ".md");
        let output = empty_tempfile(".json");
        let output_path = output.path().to_path_buf();

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["-o", output_path.to_str().unwrap_or("")])
            .assert()
            .success();

        assert_json_eq(
            &read_output(&output_path),
            json!([
                {
                    "type": "heading",
                    "props": {"level": 1},
                    "content": [{"type": "text", "text": "Hello World", "styles": {}}],
                    "children": []
                },
                {
                    "type": "paragraph",
                    "content": [{"type": "text", "text": "Some paragraph text.", "styles": {}}],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn convert_stdin_to_stdout() {
        let assert = docspec_cmd()
            .args(["convert", "--from", "markdown", "--to", "blocknote"])
            .write_stdin("# Hello\n")
            .assert()
            .success();

        assert_json_eq(
            &String::from_utf8_lossy(&assert.get_output().stdout),
            json!([
                {
                    "type": "heading",
                    "props": {"level": 1},
                    "content": [{"type": "text", "text": "Hello", "styles": {}}],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn dash_means_stdin() {
        let assert = docspec_cmd()
            .args(["convert", "-", "--from", "markdown", "--to", "blocknote"])
            .write_stdin("# Dash Input\n")
            .assert()
            .success();

        assert_json_eq(
            &String::from_utf8_lossy(&assert.get_output().stdout),
            json!([
                {
                    "type": "heading",
                    "props": {"level": 1},
                    "content": [{"type": "text", "text": "Dash Input", "styles": {}}],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn empty_markdown_file() {
        let input = empty_tempfile(".md");
        let output = empty_tempfile(".json");
        let output_path = output.path().to_path_buf();

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["-o", output_path.to_str().unwrap_or("")])
            .assert()
            .success();

        assert_eq!(read_output(&output_path), "[]\n");
    }

    #[test]
    fn explicit_format_flags() {
        let input = markdown_tempfile(b"# Explicit\n", ".txt");
        let output = empty_tempfile(".txt");
        let output_path = output.path().to_path_buf();

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args([
                "--from",
                "markdown",
                "--to",
                "blocknote",
                "-o",
                output_path.to_str().unwrap_or(""),
            ])
            .assert()
            .success();

        assert_json_eq(
            &read_output(&output_path),
            json!([
                {
                    "type": "heading",
                    "props": {"level": 1},
                    "content": [{"type": "text", "text": "Explicit", "styles": {}}],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn heading_levels_conversion() {
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/markdown/heading_levels.md"
        );

        let assert = docspec_cmd()
            .args(["convert", fixture, "--to", "blocknote"])
            .assert()
            .success();

        assert_json_eq(
            &String::from_utf8_lossy(&assert.get_output().stdout),
            json!([
                {
                    "type": "heading",
                    "props": {"level": 1},
                    "content": [{"type": "text", "text": "Heading Level 1", "styles": {}}],
                    "children": []
                },
                {
                    "type": "heading",
                    "props": {"level": 2},
                    "content": [{"type": "text", "text": "Heading Level 2", "styles": {}}],
                    "children": []
                },
                {
                    "type": "heading",
                    "props": {"level": 3},
                    "content": [{"type": "text", "text": "Heading Level 3", "styles": {}}],
                    "children": []
                },
                {
                    "type": "heading",
                    "props": {"level": 4},
                    "content": [{"type": "text", "text": "Heading Level 4", "styles": {}}],
                    "children": []
                },
                {
                    "type": "heading",
                    "props": {"level": 5},
                    "content": [{"type": "text", "text": "Heading Level 5", "styles": {}}],
                    "children": []
                },
                {
                    "type": "heading",
                    "props": {"level": 6},
                    "content": [{"type": "text", "text": "Heading Level 6", "styles": {}}],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn help_flag() {
        docspec_cmd()
            .args(["convert", "--help"])
            .assert()
            .success()
            // clap lays out the option list; only the flag names are DocSpec's.
            .stdout(contains("--from"))
            .stdout(contains("--to"))
            .stdout(contains("--output"))
            .stdout(contains("--color"));
    }

    #[test]
    fn no_arguments_prints_help() {
        docspec_cmd()
            .env_remove("CLICOLOR_FORCE")
            .assert()
            .failure()
            // clap formats the usage text.
            .stderr(contains("Usage: docspec <COMMAND>"));
    }

    #[test]
    fn invalid_arguments_exits_2() {
        docspec_cmd()
            .arg("--invalid-flag-xyz")
            .assert()
            .failure()
            .code(2);
    }

    #[test]
    fn missing_input_file_exits_66() {
        docspec_cmd()
            .args([
                "convert",
                "/tmp/nonexistent-docspec-test-file-xyz.md",
                "-t",
                "blocknote",
            ])
            .assert()
            .code(66)
            // The OS supplies the message tail after the colon.
            .stderr(contains(
                "error: cannot read input `/tmp/nonexistent-docspec-test-file-xyz.md`: ",
            ));
    }

    #[test]
    fn no_color_env_disables_ansi() {
        docspec_cmd()
            .env("NO_COLOR", "1")
            .args([
                "convert",
                "/tmp/nonexistent-docspec-test-file-xyz.md",
                "-t",
                "blocknote",
            ])
            .assert()
            .code(66)
            // Only the absence of ANSI is DocSpec's; the OS supplies the message tail.
            .stderr(contains("\x1b[").not());
    }

    #[test]
    fn paragraph_text_conversion() {
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/markdown/paragraphs.md"
        );

        let assert = docspec_cmd()
            .args(["convert", fixture, "--to", "blocknote"])
            .assert()
            .success();

        assert_json_eq(
            &String::from_utf8_lossy(&assert.get_output().stdout),
            json!([
                {
                    "type": "paragraph",
                    "content": [
                        {"type": "text", "text": "Single paragraph with plain text.", "styles": {}}
                    ],
                    "children": []
                },
                {
                    "type": "paragraph",
                    "content": [
                        {
                            "type": "text",
                            "text": "Multiple paragraphs. This is the second paragraph.",
                            "styles": {}
                        }
                    ],
                    "children": []
                },
                {
                    "type": "paragraph",
                    "content": [
                        {"type": "text", "text": "Paragraph with ", "styles": {}},
                        {"type": "text", "text": "bold text", "styles": {"bold": true}},
                        {"type": "text", "text": " in the middle.", "styles": {}}
                    ],
                    "children": []
                },
                {
                    "type": "paragraph",
                    "content": [
                        {"type": "text", "text": "Paragraph with ", "styles": {}},
                        {"type": "text", "text": "italic text", "styles": {"italic": true}},
                        {"type": "text", "text": " in the middle.", "styles": {}}
                    ],
                    "children": []
                },
                {
                    "type": "paragraph",
                    "content": [
                        {"type": "text", "text": "Paragraph with ", "styles": {}},
                        {
                            "type": "text",
                            "text": "bold and italic text",
                            "styles": {"bold": true, "italic": true}
                        },
                        {"type": "text", "text": " combined.", "styles": {}}
                    ],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn same_input_output_exits_2() {
        let input = markdown_tempfile(b"# Test\n", ".md");
        let path_str = input.path().to_str().unwrap_or("");

        docspec_cmd()
            .args(["convert", path_str, "-o", path_str])
            .assert()
            .code(2)
            .stderr("error: input and output paths refer to the same file\n");
    }

    /// Converts `input` onto `output` inside `dir` and asserts the run is
    /// refused as the same file, with the input bytes left untouched.
    fn assert_same_file_refused(dir: &std::path::Path, input: &str, output: &str) {
        docspec_cmd()
            .current_dir(dir)
            .args(["convert", input, "-o", output, "--to", "html"])
            .assert()
            .code(2)
            .stderr("error: input and output paths refer to the same file\n");
        assert_eq!(std::fs::read(dir.join("in.md")).unwrap(), b"# Test\n");
    }

    #[test]
    fn same_input_output_through_dot_slash_exits_2() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("in.md"), b"# Test\n").unwrap();
        assert_same_file_refused(dir.path(), "./in.md", "in.md");
    }

    #[test]
    fn same_input_output_through_absolute_path_exits_2() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("in.md"), b"# Test\n").unwrap();
        let absolute = dir.path().join("in.md");
        assert_same_file_refused(dir.path(), absolute.to_str().unwrap(), "in.md");
    }

    #[cfg(unix)]
    #[test]
    fn same_input_output_through_symlink_exits_2() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("in.md"), b"# Test\n").unwrap();
        std::os::unix::fs::symlink("in.md", dir.path().join("alias.md")).unwrap();
        assert_same_file_refused(dir.path(), "alias.md", "in.md");
    }

    #[cfg(unix)]
    #[test]
    fn same_input_output_through_hard_link_exits_2() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("in.md"), b"# Test\n").unwrap();
        std::fs::hard_link(dir.path().join("in.md"), dir.path().join("link.md")).unwrap();
        assert_same_file_refused(dir.path(), "in.md", "link.md");
    }

    #[test]
    fn same_missing_path_exits_2() {
        let dir = tempfile::tempdir().unwrap();
        docspec_cmd()
            .current_dir(dir.path())
            .args(["convert", "in.md", "-o", "in.md", "--to", "html"])
            .assert()
            .code(2)
            .stderr("error: input and output paths refer to the same file\n");
    }

    // The `.xyz` input has no detectable format and no `--from`, so a run that
    // skipped the lookup error would exit 2 at format detection instead.
    #[cfg(target_os = "linux")]
    #[test]
    fn output_lookup_error_is_reported_not_skipped() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("in.xyz"), b"# Test\n").unwrap();
        std::os::unix::fs::symlink("loop.html", dir.path().join("loop.html")).unwrap();
        docspec_cmd()
            .current_dir(dir.path())
            .args(["convert", "in.xyz", "-o", "loop.html"])
            .assert()
            .code(73)
            .stderr(
                "error: cannot create output `loop.html`: \
                 Too many levels of symbolic links (os error 40)\n",
            );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn input_lookup_error_is_reported_not_skipped() {
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("loop.xyz", dir.path().join("loop.xyz")).unwrap();
        docspec_cmd()
            .current_dir(dir.path())
            .args(["convert", "loop.xyz", "-o", "out.html"])
            .assert()
            .code(74)
            .stderr(
                "error: cannot read input `loop.xyz`: \
                 Too many levels of symbolic links (os error 40)\n",
            );
    }

    #[test]
    fn stdin_dash_with_existing_output_file_is_not_refused() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("out.html"), b"old\n").unwrap();
        docspec_cmd()
            .current_dir(dir.path())
            .args(["convert", "-", "--from", "markdown", "-o", "out.html"])
            .write_stdin("x\n")
            .assert()
            .success()
            .stderr("");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("out.html")).unwrap(),
            "<html><body><p>x</p></body></html>\n"
        );
    }

    #[test]
    fn unknown_extension_requires_from_flag() {
        let input = markdown_tempfile(b"# Hello\n", ".xyz");

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["-t", "blocknote"])
            .assert()
            .code(2)
            .stderr("error: cannot detect input format: use --from\n");
    }

    #[test]
    fn unsupported_input_format_exits_2() {
        let input = markdown_tempfile(b"[]", ".json");

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["-t", "blocknote"])
            .assert()
            .code(2)
            .stderr("error: cannot detect input format: use --from\n");
    }

    #[test]
    fn html_file_to_blocknote_via_extension_autodetect() {
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/html/paragraphs.html"
        );
        let expected = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/blocknote/paragraphs_from_html.json"
        ));
        let expected_value: serde_json::Value =
            serde_json::from_str(expected).unwrap_or_else(|_| std::process::abort());

        let assert = docspec_cmd()
            .args(["convert", fixture, "--to", "blocknote"])
            .assert()
            .success();

        let stdout = String::from_utf8(assert.get_output().stdout.clone())
            .unwrap_or_else(|_| std::process::abort());
        assert!(
            stdout.ends_with('\n'),
            "CLI stdout output should end with a newline: {stdout:?}"
        );
        let actual_value: serde_json::Value =
            serde_json::from_str(&stdout).unwrap_or_else(|_| std::process::abort());
        assert_eq!(actual_value, expected_value);
    }

    #[test]
    fn html_to_stdout_defaults_to_blocknote_output() {
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/html/paragraphs.html"
        );
        let expected = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/blocknote/paragraphs_from_html.json"
        ));
        let expected_value: serde_json::Value =
            serde_json::from_str(expected).unwrap_or_else(|_| std::process::abort());

        let assert = docspec_cmd().arg("convert").arg(fixture).assert().success();

        let stdout = String::from_utf8(assert.get_output().stdout.clone())
            .unwrap_or_else(|_| std::process::abort());
        assert!(
            stdout.ends_with('\n'),
            "CLI stdout output should end with a newline: {stdout:?}"
        );
        let actual_value: serde_json::Value =
            serde_json::from_str(&stdout).unwrap_or_else(|_| std::process::abort());
        assert_eq!(actual_value, expected_value);
    }

    #[test]
    fn html_explicit_from_flag_via_stdin() {
        let assert = docspec_cmd()
            .args(["convert", "--from", "html", "--to", "blocknote", "-"])
            .write_stdin("<p>hello world</p>")
            .assert()
            .success();

        assert_json_eq(
            &String::from_utf8_lossy(&assert.get_output().stdout),
            json!([
                {
                    "type": "paragraph",
                    "content": [{"type": "text", "text": "hello world", "styles": {}}],
                    "children": []
                }
            ]),
        );
    }

    #[test]
    fn empty_html_file_produces_empty_blocknote_array() {
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/html/empty.html"
        );
        docspec_cmd()
            .args(["convert", fixture, "--to", "blocknote"])
            .assert()
            .success()
            .stdout("[]\n");
    }

    #[test]
    fn clap_rejects_blocknote_input_with_exit_code_2() {
        docspec_cmd()
            .args(["convert", "--from", "blocknote", "x.md"])
            .env_remove("CLICOLOR_FORCE")
            .assert()
            .failure()
            .code(2)
            // clap formats the invalid-value error.
            .stderr(contains("invalid value 'blocknote' for '--from <FROM>'"));
    }

    #[test]
    fn clap_accepts_markdown_output_format() {
        docspec_cmd()
            .args(["convert", "--to", "markdown", "x.md"])
            .assert()
            .code(66)
            // The OS supplies the message tail after the colon.
            .stderr(contains("error: cannot read input `x.md`: "));
    }

    #[test]
    fn version_flag() {
        docspec_cmd()
            .arg("--version")
            .assert()
            .success()
            .stdout(predicates::str::is_match(r"docspec \d+\.\d+\.\d+").unwrap());
    }

    #[test]
    fn convert_markdown_stdin_to_html_stdout() {
        docspec_cmd()
            .args(["convert", "--from", "markdown", "--to", "html"])
            .write_stdin("Hello world")
            .assert()
            .success()
            .stdout("<html><body><p>Hello world</p></body></html>\n");
    }

    #[test]
    fn markdown_rule_becomes_hr_in_html() {
        docspec_cmd()
            .args(["convert", "--from", "markdown", "--to", "html"])
            .write_stdin("a\n\n---\n\nb")
            .assert()
            .success()
            .stdout("<html><body><p>a</p><hr><p>b</p></body></html>\n");
    }

    #[test]
    fn markdown_heading_becomes_h1_in_html() {
        docspec_cmd()
            .args(["convert", "--from", "markdown", "--to", "html"])
            .write_stdin("# Title\n\nKept paragraph")
            .assert()
            .success()
            .stdout("<html><body><h1>Title</h1><p>Kept paragraph</p></body></html>\n");
    }

    #[test]
    fn convert_markdown_to_html_file_via_extension_autodetect() {
        let input = markdown_tempfile(b"Hello world\n", ".md");
        let output = empty_tempfile(".html");
        let output_path = output.path().to_path_buf();

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["-o", output_path.to_str().unwrap_or("")])
            .assert()
            .success();

        assert_eq!(
            read_output(&output_path),
            "<html><body><p>Hello world</p></body></html>\n"
        );
    }

    #[test]
    fn convert_markdown_stdin_to_oxa_stdout() {
        let assert = docspec_cmd()
            .args(["convert", "--from", "markdown", "--to", "oxa"])
            .write_stdin("Hello world")
            .assert()
            .success();

        assert_json_eq(
            &String::from_utf8_lossy(&assert.get_output().stdout),
            json!({
                "type": "Document",
                "children": [
                    {"type": "Paragraph", "children": [{"type": "Text", "value": "Hello world"}]}
                ]
            }),
        );
    }

    #[test]
    fn convert_markdown_heading_to_oxa() {
        let assert = docspec_cmd()
            .args(["convert", "--from", "markdown", "--to", "oxa"])
            .write_stdin("# Title")
            .assert()
            .success();

        assert_json_eq(
            &String::from_utf8_lossy(&assert.get_output().stdout),
            json!({
                "type": "Document",
                "children": [
                    {"type": "Heading", "level": 1, "children": [{"type": "Text", "value": "Title"}]}
                ]
            }),
        );
    }

    #[test]
    fn convert_markdown_stdin_to_pandoc_native_stdout() {
        docspec_cmd()
            .args(["convert", "--from", "markdown", "--to", "pandoc-native"])
            .write_stdin("Hello world")
            .assert()
            .success()
            .stdout(concat!(r#"[Para [Str "Hello world"]]"#, "\n"));
    }

    #[test]
    fn convert_docx_code_block_to_pandoc_native_keeps_line_breaks() {
        // Same code string as Pandoc's own DOCX reader on this fixture (#476).
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/docx/pandoc/codeblock.docx"
        );
        docspec_cmd()
            .args(["convert", "--from", "docx", "--to", "pandoc-native", fixture])
            .assert()
            .success()
            .stdout(concat!(
                r#"[Para [Str "This is some code:"],"#,
                r#"CodeBlock ("",[],[]) "readDocx :: ReaderOptions\n         -> B.ByteString\n         -> Pandoc","#,
                r#"Para [Str "from the beginning of the docx reader."]]"#,
                "\n"
            ));
    }

    #[test]
    fn json_extension_without_to_flag_still_picks_blocknote() {
        // Regression guard: .json is ambiguous; auto-detection must NOT pick oxa.
        let input = markdown_tempfile(b"Hello\n", ".md");
        let output = empty_tempfile(".json");
        let output_path = output.path().to_path_buf();

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["-o", output_path.to_str().unwrap_or("")])
            .assert()
            .success();

        assert_json_eq(
            &read_output(&output_path),
            json!([
                {
                    "type": "paragraph",
                    "content": [{"type": "text", "text": "Hello", "styles": {}}],
                    "children": []
                }
            ]),
        );
    }
    #[test]
    fn native_extension_without_to_flag_picks_pandoc_native() {
        let input = markdown_tempfile(b"Hello\n", ".md");
        let output = empty_tempfile(".native");
        let output_path = output.path().to_path_buf();

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["-o", output_path.to_str().unwrap_or("")])
            .assert()
            .success();

        assert_eq!(
            read_output(&output_path),
            concat!(r#"[Para [Str "Hello"]]"#, "\n")
        );
    }

    #[test]
    fn bare_invocation_shows_help_and_exits_nonzero() {
        docspec_cmd()
            .env_remove("CLICOLOR_FORCE")
            .assert()
            .failure()
            // clap formats the usage text.
            .stderr(contains("Usage: docspec <COMMAND>"));
    }

    #[test]
    fn convert_docx_file_to_blocknote_stdout() {
        let doc_xml = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>hello</w:t></w:r></w:p></w:body></w:document>"#;
        let bytes = synth_docx(SIMPLE_RELS, doc_xml);
        let input = markdown_tempfile(&bytes, ".docx");

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["--to", "blocknote"])
            .assert()
            .success()
            .stdout(concat!(r#"[{"type":"paragraph","content":[{"type":"text","text":"hello","styles":{}}],"children":[]}]"#, "\n"));
    }

    #[test]
    fn convert_odt_file_to_blocknote_stdout() {
        let bytes = synth_odt("<office:text><text:p>hello</text:p></office:text>");
        let input = markdown_tempfile(&bytes, ".odt");

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["--to", "blocknote"])
            .assert()
            .success()
            .stdout(concat!(r#"[{"type":"paragraph","content":[{"type":"text","text":"hello","styles":{}}],"children":[]}]"#, "\n"));
    }

    #[test]
    fn odt_link_becomes_blocknote_link() {
        let bytes = synth_odt(
            r#"<office:text><text:p>see <text:a xlink:href="https://example.com/">docs</text:a></text:p></office:text>"#,
        );
        let input = markdown_tempfile(&bytes, ".odt");

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["--to", "blocknote"])
            .assert()
            .success()
            .stdout(concat!(r#"[{"type":"paragraph","content":[{"type":"text","text":"see ","styles":{}},{"type":"link","href":"https://example.com/","content":[{"type":"text","text":"docs","styles":{}}]}],"children":[]}]"#, "\n"));
    }

    #[test]
    fn odt_list_becomes_blocknote_bullet_list() {
        let bytes = synth_odt(concat!(
            "<office:text><text:list><text:list-item><text:p>a</text:p></text:list-item>",
            "<text:list-item><text:p>b</text:p></text:list-item></text:list></office:text>"
        ));
        let input = markdown_tempfile(&bytes, ".odt");

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["--to", "blocknote"])
            .assert()
            .success()
            .stdout(concat!(r#"[{"type":"bulletListItem","content":[{"type":"text","text":"a","styles":{}}],"children":[]},{"type":"bulletListItem","content":[{"type":"text","text":"b","styles":{}}],"children":[]}]"#, "\n"));
    }

    #[test]
    fn convert_docx_stdin_to_blocknote_stdout() {
        let doc_xml = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>hello</w:t></w:r></w:p></w:body></w:document>"#;
        let bytes = synth_docx(SIMPLE_RELS, doc_xml);

        docspec_cmd()
            .args(["convert", "--from", "docx", "--to", "blocknote"])
            .write_stdin(bytes)
            .assert()
            .success()
            .stdout(concat!(r#"[{"type":"paragraph","content":[{"type":"text","text":"hello","styles":{}}],"children":[]}]"#, "\n"));
    }

    #[test]
    fn docx_stdin_without_from_flag_errors() {
        let doc_xml = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>hello</w:t></w:r></w:p></w:body></w:document>"#;
        let bytes = synth_docx(SIMPLE_RELS, doc_xml);

        docspec_cmd()
            .args(["convert", "--to", "blocknote"])
            .write_stdin(bytes)
            .assert()
            .code(2)
            .stderr("error: cannot detect input format: use --from\n");
    }

    #[test]
    fn bom_prefixed_markdown_file_strips_bom() {
        let content = b"\xef\xbb\xbf# Hello";
        let input = markdown_tempfile(content, ".md");

        docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .args(["--to", "blocknote"])
            .assert()
            .success()
            .stdout(concat!(r#"[{"type":"heading","props":{"level":1},"content":[{"type":"text","text":"Hello","styles":{}}],"children":[]}]"#, "\n"));
    }

    #[test]
    fn bom_prefixed_markdown_stdin_strips_bom() {
        let content = b"\xef\xbb\xbf# Hello";

        docspec_cmd()
            .args(["convert", "--from", "markdown", "--to", "blocknote"])
            .write_stdin(content.as_ref())
            .assert()
            .success()
            .stdout(concat!(r#"[{"type":"heading","props":{"level":1},"content":[{"type":"text","text":"Hello","styles":{}}],"children":[]}]"#, "\n"));
    }

    #[test]
    fn clap_rejects_unknown_input_format() {
        docspec_cmd()
            .args(["convert", "--from", "pdf", "--to", "blocknote"])
            .env_remove("CLICOLOR_FORCE")
            .assert()
            .code(2)
            // clap formats the invalid-value error.
            .stderr(contains("invalid value 'pdf' for '--from <FROM>'"));
    }

    #[test]
    fn convert_docx_with_image_via_file_path_emits_data_uri() {
        let bytes = synth_docx_with_image_png();
        let input = markdown_tempfile(&bytes, ".docx");

        let assert = docspec_cmd()
            .arg("convert")
            .arg(input.path())
            .assert()
            .success();

        let stdout = assert.get_output().stdout.clone();
        let json: serde_json::Value =
            serde_json::from_slice(&stdout).unwrap_or_else(|_| std::process::abort());

        let image_node = find_image_node(&json);
        assert!(
            image_node.is_some(),
            "expected at least one image node in output: {json}"
        );
        let url = image_node
            .unwrap_or_else(|| std::process::abort())
            .get("props")
            .and_then(|p| p.get("url"))
            .and_then(|u| u.as_str())
            .unwrap_or("");
        assert!(
            url.starts_with("data:image/png;base64,"),
            "expected data URI starting with 'data:image/png;base64,', got: {url:?}"
        );
    }

    #[test]
    fn convert_docx_with_image_via_stdin_emits_data_uri() {
        let bytes = synth_docx_with_image_png();

        let assert = docspec_cmd()
            .args(["convert", "--from", "docx"])
            .write_stdin(bytes)
            .assert()
            .success();

        let stdout = assert.get_output().stdout.clone();
        let json: serde_json::Value =
            serde_json::from_slice(&stdout).unwrap_or_else(|_| std::process::abort());

        let image_node = find_image_node(&json);
        assert!(
            image_node.is_some(),
            "expected at least one image node in output: {json}"
        );
        let url = image_node
            .unwrap_or_else(|| std::process::abort())
            .get("props")
            .and_then(|p| p.get("url"))
            .and_then(|u| u.as_str())
            .unwrap_or("");
        assert!(
            url.starts_with("data:image/png;base64,"),
            "expected data URI starting with 'data:image/png;base64,', got: {url:?}"
        );
    }

    mod exit_codes {
        use super::*;

        #[test]
        fn malformed_input_exits_65() {
            let truncated = synth_docx(
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
                r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>whole</w:t></w:r></w:p>"#,
            );
            let input = markdown_tempfile(&truncated, ".docx");
            docspec_cmd()
                .args(["convert", input.path().to_str().unwrap()])
                .assert()
                .code(65)
                .stderr(
                    "error: parse error: malformed document.xml: unexpected EOF inside <w:body>\n",
                );
        }

        /// A DOCX with 5000 paragraphs whose `document.xml` is cut off, so the
        /// conversion writes well past the output buffer before it fails.
        fn truncated_long_docx() -> Vec<u8> {
            let paragraphs = "<w:p><w:r><w:t>paragraph</w:t></w:r></w:p>".repeat(5000);
            synth_docx(
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
                &format!(
                    r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{paragraphs}"#
                ),
            )
        }

        fn dir_listing(dir: &std::path::Path) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }

        #[test]
        fn failed_conversion_keeps_previous_output() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("in.docx"), truncated_long_docx()).unwrap();
            std::fs::write(dir.path().join("out.json"), b"GOOD PREVIOUS OUTPUT\n").unwrap();
            docspec_cmd()
                .current_dir(dir.path())
                .args(["convert", "in.docx", "-o", "out.json"])
                .assert()
                .code(65)
                .stderr(
                    "error: parse error: malformed document.xml: unexpected EOF inside <w:body>\n",
                );
            assert_eq!(
                std::fs::read(dir.path().join("out.json")).unwrap(),
                b"GOOD PREVIOUS OUTPUT\n"
            );
            assert_eq!(dir_listing(dir.path()), ["in.docx", "out.json"]);
        }

        #[test]
        fn failed_conversion_leaves_no_output_file() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("in.docx"), truncated_long_docx()).unwrap();
            docspec_cmd()
                .current_dir(dir.path())
                .args(["convert", "in.docx", "-o", "out.json"])
                .assert()
                .code(65);
            assert_eq!(dir_listing(dir.path()), ["in.docx"]);
        }

        #[cfg(unix)]
        #[test]
        fn successful_conversion_keeps_output_mode() {
            use std::os::unix::fs::PermissionsExt as _;
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("in.md"), b"x\n").unwrap();
            let out = dir.path().join("out.html");
            std::fs::write(&out, b"old\n").unwrap();
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o640)).unwrap();
            docspec_cmd()
                .current_dir(dir.path())
                .args(["convert", "in.md", "-o", "out.html"])
                .assert()
                .success()
                .stderr("");
            assert_eq!(
                std::fs::read_to_string(&out).unwrap(),
                "<html><body><p>x</p></body></html>\n"
            );
            assert_eq!(
                std::fs::metadata(&out).unwrap().permissions().mode() & 0o777,
                0o640
            );
        }

        #[cfg(unix)]
        #[test]
        fn new_output_gets_default_file_mode() {
            use std::os::unix::fs::PermissionsExt as _;
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("in.md"), b"x\n").unwrap();
            // A file the test creates the ordinary way shows what umask allows.
            std::fs::write(dir.path().join("probe"), b"").unwrap();
            let expected = std::fs::metadata(dir.path().join("probe"))
                .unwrap()
                .permissions()
                .mode();
            docspec_cmd()
                .current_dir(dir.path())
                .args(["convert", "in.md", "-o", "out.html"])
                .assert()
                .success();
            assert_eq!(
                std::fs::metadata(dir.path().join("out.html"))
                    .unwrap()
                    .permissions()
                    .mode(),
                expected
            );
        }

        #[cfg(unix)]
        #[test]
        fn symlinked_output_is_written_through() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("in.md"), b"x\n").unwrap();
            std::fs::write(dir.path().join("target.html"), b"old\n").unwrap();
            std::os::unix::fs::symlink("target.html", dir.path().join("link.html")).unwrap();
            docspec_cmd()
                .current_dir(dir.path())
                .args(["convert", "in.md", "-o", "link.html"])
                .assert()
                .success()
                .stderr("");
            assert!(std::fs::symlink_metadata(dir.path().join("link.html"))
                .unwrap()
                .file_type()
                .is_symlink());
            assert_eq!(
                std::fs::read_to_string(dir.path().join("target.html")).unwrap(),
                "<html><body><p>x</p></body></html>\n"
            );
        }

        #[cfg(unix)]
        #[test]
        fn read_only_output_exits_77_and_is_kept() {
            use std::os::unix::fs::PermissionsExt as _;
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("in.md"), b"x\n").unwrap();
            let out = dir.path().join("out.html");
            std::fs::write(&out, b"old\n").unwrap();
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o444)).unwrap();
            let Err(denied) = std::fs::OpenOptions::new().write(true).open(&out) else {
                return; // root ignores mode bits; nothing to assert
            };
            docspec_cmd()
                .current_dir(dir.path())
                .args(["convert", "in.md", "-o", "out.html"])
                .assert()
                .code(77)
                .stderr(format!(
                    "error: cannot create output `out.html`: {denied}\n"
                ));
            assert_eq!(std::fs::read(&out).unwrap(), b"old\n");
            assert_eq!(dir_listing(dir.path()), ["in.md", "out.html"]);
        }

        #[cfg(unix)]
        #[test]
        fn dangling_symlink_output_creates_its_target() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("in.md"), b"x\n").unwrap();
            std::os::unix::fs::symlink("target.html", dir.path().join("link.html")).unwrap();
            docspec_cmd()
                .current_dir(dir.path())
                .args(["convert", "in.md", "-o", "link.html"])
                .assert()
                .success()
                .stderr("");
            assert!(std::fs::symlink_metadata(dir.path().join("link.html"))
                .unwrap()
                .file_type()
                .is_symlink());
            assert_eq!(
                std::fs::read_to_string(dir.path().join("target.html")).unwrap(),
                "<html><body><p>x</p></body></html>\n"
            );
        }

        #[test]
        fn uncreatable_output_exits_73() {
            let input = markdown_tempfile(b"# Hi\n", ".md");
            let dir = tempfile::tempdir().unwrap();
            let output = dir.path().join("missing").join("out.json");
            docspec_cmd()
                .args([
                    "convert",
                    input.path().to_str().unwrap(),
                    "-o",
                    output.to_str().unwrap(),
                ])
                .assert()
                .code(73)
                // The OS supplies the message tail; it must not name the temp file.
                .stderr(format!(
                    "error: cannot create output `{}`: {}\n",
                    output.display(),
                    std::fs::File::create(&output).unwrap_err()
                ));
        }

        #[cfg(unix)]
        #[test]
        fn unreadable_input_exits_77() {
            use std::os::unix::fs::PermissionsExt as _;
            let input = markdown_tempfile(b"# Hi\n", ".md");
            std::fs::set_permissions(input.path(), std::fs::Permissions::from_mode(0o000)).unwrap();
            if std::fs::File::open(input.path()).is_ok() {
                return; // root ignores mode bits; nothing to assert
            }
            docspec_cmd()
                .args(["convert", input.path().to_str().unwrap()])
                .assert()
                .code(77)
                // The OS supplies the message tail after "Permission denied".
                .stderr(contains(format!(
                    "error: cannot read input `{}`: Permission denied",
                    input.path().display()
                )));
        }

        #[test]
        fn directory_input_exits_66() {
            let dir = tempfile::tempdir().unwrap();
            for format in ["markdown", "docx"] {
                docspec_cmd()
                    .args(["convert", "--from", format, dir.path().to_str().unwrap()])
                    .assert()
                    .code(66)
                    .stderr(format!(
                        "error: cannot read input `{}`: is a directory\n",
                        dir.path().display()
                    ));
            }
        }

        #[test]
        fn invalid_utf8_input_exits_65() {
            let input = markdown_tempfile(b"\xff\xfe# bad", ".md");
            docspec_cmd()
                .args(["convert", input.path().to_str().unwrap()])
                .assert()
                .code(65)
                .stderr(format!(
                    "error: cannot read input `{}`: stream did not contain valid UTF-8\n",
                    input.path().display()
                ));
            docspec_cmd()
                .args(["convert", "--from", "markdown", "-"])
                .write_stdin(&b"\xff\xfe# bad"[..])
                .assert()
                .code(65)
                .stderr("error: I/O error: stream did not contain valid UTF-8\n");
        }

        #[cfg(target_os = "linux")]
        #[test]
        fn write_failure_exits_74() {
            let input = markdown_tempfile(b"# Hi\n", ".md");
            docspec_cmd()
                .args(["convert", input.path().to_str().unwrap(), "-o", "/dev/full"])
                .assert()
                .code(74);
        }

        #[test]
        fn undetectable_format_from_stdin_exits_2() {
            docspec_cmd()
                .args(["convert", "-"])
                .write_stdin("# Hi\n")
                .assert()
                .code(2)
                .stderr("error: cannot detect input format: use --from\n");
        }

        #[test]
        fn clap_usage_error_exits_2() {
            docspec_cmd().args(["convert", "--bogus"]).assert().code(2);
        }

        #[test]
        fn help_exits_0_and_lists_exit_codes() {
            for args in [&["--help"][..], &["convert", "--help"][..]] {
                docspec_cmd()
                    .args(args)
                    .assert()
                    .success()
                    // clap lays out the help above; the exit-status block is DocSpec's.
                    .stdout(predicates::str::ends_with(concat!(
                        "\nExit status:\n",
                        "  0   success\n",
                        "  2   command used incorrectly (usage, bad flag or value, format not given)\n",
                        "  65  the input document is malformed or cannot be converted\n",
                        "  66  the input file does not exist or is a directory\n",
                        "  69  the HTTP server cannot listen on the given address\n",
                        "  70  internal DocSpec error\n",
                        "  71  the operating system refused a resource\n",
                        "  73  the output file cannot be created\n",
                        "  74  I/O failed while reading or writing\n",
                        "  77  permission denied\n",
                        "\nCodes above 2 follow <sysexits.h>.\n",
                    )));
            }
        }

        #[cfg(feature = "http")]
        #[test]
        fn http_address_in_use_exits_69() {
            let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = holder.local_addr().unwrap().port().to_string();
            docspec_cmd()
                .args(["http", "--host", "127.0.0.1", "--port", &port])
                .assert()
                .code(69);
            drop(holder);
        }
    }
}

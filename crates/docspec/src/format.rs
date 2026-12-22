use std::path::Path;
use std::str::FromStr;

use docspec_core::Error;

/// Input format for document conversion.
///
/// New variants are appended (not inserted) so the discriminants of existing
/// variants stay stable across releases — see
/// [Cargo SemVer: discriminant changes](https://doc.rust-lang.org/cargo/reference/semver.html).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InputFormat {
    /// HTML (paragraph-only; `<p>` elements and text within them only).
    /// Available when the `html` feature is enabled.
    #[cfg(feature = "html")]
    Html,
    /// Markdown (`CommonMark` + GFM). Available when the `markdown` feature is enabled.
    #[cfg(feature = "markdown")]
    Markdown,
    /// DOCX format (paragraphs, headings, tables, lists, hyperlinks, images, and run styles).
    /// Available when the `docx` feature is enabled.
    #[cfg(feature = "docx")]
    Docx,
    /// ODT — paragraphs, headings, links, and bullet lists.
    /// Available when the `odt` feature is enabled.
    #[cfg(feature = "odt")]
    Odt,
}

/// Output format for document conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OutputFormat {
    /// `BlockNote` JSON. Available when the `blocknote` feature is enabled.
    #[cfg(feature = "blocknote-writer")]
    Blocknote,
    /// HTML5 (paragraphs, headings, thematic breaks, code blocks and text; `<p>`,
    /// `<h1>`–`<h6>`, `<hr>` and `<pre><code>` elements only).
    /// Available when the `html-writer` feature is enabled.
    #[cfg(feature = "html-writer")]
    Html,
    /// `oxa.dev` JSON. Available when the `oxa` feature is enabled.
    #[cfg(feature = "oxa-writer")]
    Oxa,
    /// Pandoc native block-list syntax. Available when the `pandoc-native` feature is enabled.
    #[cfg(feature = "pandoc-native-writer")]
    PandocNative,
    /// Markdown (`CommonMark`, paragraphs and headings only).
    /// Available when the `markdown-writer` feature is enabled.
    #[cfg(feature = "markdown-writer")]
    Markdown,
}

impl InputFormat {
    /// Every input format compiled into this build, in the order user interfaces list them.
    pub const ALL: &'static [Self] = &[
        #[cfg(feature = "docx")]
        Self::Docx,
        #[cfg(feature = "html")]
        Self::Html,
        #[cfg(feature = "markdown")]
        Self::Markdown,
        #[cfg(feature = "odt")]
        Self::Odt,
    ];

    /// The format's canonical name, as accepted by [`FromStr`]: `docx`, `html`,
    /// `markdown` or `odt`.
    #[inline]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            #[cfg(feature = "docx")]
            Self::Docx => "docx",
            #[cfg(feature = "html")]
            Self::Html => "html",
            #[cfg(feature = "markdown")]
            Self::Markdown => "markdown",
            #[cfg(feature = "odt")]
            Self::Odt => "odt",
        }
    }
}

/// Parses a canonical format [`name`](InputFormat::name). Matching is exact and
/// case-sensitive; a format whose feature is not enabled is not recognised.
impl FromStr for InputFormat {
    type Err = Error;

    #[inline]
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|format| format.name() == name)
            .ok_or_else(|| Error::Other {
                message: format!("unsupported input format: {name:?}"),
            })
    }
}

impl OutputFormat {
    /// Every output format compiled into this build, in the order user interfaces list them.
    pub const ALL: &'static [Self] = &[
        #[cfg(feature = "blocknote-writer")]
        Self::Blocknote,
        #[cfg(feature = "html-writer")]
        Self::Html,
        #[cfg(feature = "oxa-writer")]
        Self::Oxa,
        #[cfg(feature = "pandoc-native-writer")]
        Self::PandocNative,
        #[cfg(feature = "markdown-writer")]
        Self::Markdown,
    ];

    /// The format's canonical name, as accepted by [`FromStr`]: `blocknote`, `html`,
    /// `oxa`, `pandoc-native` or `markdown`.
    #[inline]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            #[cfg(feature = "blocknote-writer")]
            Self::Blocknote => "blocknote",
            #[cfg(feature = "html-writer")]
            Self::Html => "html",
            #[cfg(feature = "oxa-writer")]
            Self::Oxa => "oxa",
            #[cfg(feature = "pandoc-native-writer")]
            Self::PandocNative => "pandoc-native",
            #[cfg(feature = "markdown-writer")]
            Self::Markdown => "markdown",
        }
    }
}

/// Parses a canonical format [`name`](OutputFormat::name). Matching is exact and
/// case-sensitive; a format whose feature is not enabled is not recognised.
impl FromStr for OutputFormat {
    type Err = Error;

    #[inline]
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|format| format.name() == name)
            .ok_or_else(|| Error::Other {
                message: format!("unsupported output format: {name:?}"),
            })
    }
}

/// Detect the input format from a file path's extension.
///
/// Returns `None` if the extension is unknown or not recognized.
/// Extension matching is case-insensitive.
#[inline]
#[must_use]
pub fn detect_input_format(path: &Path) -> Option<InputFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        #[cfg(feature = "docx")]
        "docx" => Some(InputFormat::Docx),
        #[cfg(feature = "html")]
        "html" | "htm" => Some(InputFormat::Html),
        #[cfg(feature = "markdown")]
        "md" | "markdown" => Some(InputFormat::Markdown),
        #[cfg(feature = "odt")]
        "odt" => Some(InputFormat::Odt),
        _ => None,
    }
}

/// Detect the output format from a file path's extension.
///
/// Returns `None` if the extension is unknown or not recognized.
/// Extension matching is case-insensitive.
///
/// Note: `OutputFormat::Oxa` is not currently auto-detected. Both `BlockNote`
/// and `oxa.dev` emit JSON, so the `.json` extension is ambiguous; callers must
/// select `OutputFormat::Oxa` explicitly.
#[inline]
#[must_use]
pub fn detect_output_format(path: &Path) -> Option<OutputFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        #[cfg(feature = "html-writer")]
        "html" | "htm" => Some(OutputFormat::Html),
        #[cfg(feature = "blocknote-writer")]
        "json" => Some(OutputFormat::Blocknote),
        #[cfg(feature = "pandoc-native-writer")]
        "native" => Some(OutputFormat::PandocNative),
        #[cfg(feature = "markdown-writer")]
        "md" | "markdown" => Some(OutputFormat::Markdown),
        _ => None,
    }
}

/// Strip a UTF-8 byte-order mark (U+FEFF) from the start of `input`, if present.
///
/// Returns a subslice of `input` with the leading BOM removed, or `input`
/// unchanged if no BOM is present.
#[inline]
#[must_use]
pub fn strip_bom(input: &str) -> &str {
    input.strip_prefix('\u{FEFF}').unwrap_or(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_input_format_parses_from_its_name() {
        for &format in InputFormat::ALL {
            assert_eq!(format.name().parse::<InputFormat>().ok(), Some(format));
        }
    }

    #[test]
    fn every_output_format_parses_from_its_name() {
        for &format in OutputFormat::ALL {
            assert_eq!(format.name().parse::<OutputFormat>().ok(), Some(format));
        }
    }

    #[cfg(all(
        feature = "docx",
        feature = "html",
        feature = "markdown",
        feature = "odt"
    ))]
    #[test]
    fn input_format_names() {
        let names: Vec<&str> = InputFormat::ALL.iter().map(|f| f.name()).collect();
        assert_eq!(names, ["docx", "html", "markdown", "odt"]);
    }

    #[cfg(all(
        feature = "blocknote-writer",
        feature = "html-writer",
        feature = "oxa-writer",
        feature = "pandoc-native-writer",
        feature = "markdown-writer"
    ))]
    #[test]
    fn output_format_names() {
        let names: Vec<&str> = OutputFormat::ALL.iter().map(|f| f.name()).collect();
        assert_eq!(
            names,
            ["blocknote", "html", "oxa", "pandoc-native", "markdown"]
        );
    }

    #[test]
    fn unknown_input_format_name_is_an_error() {
        assert_eq!(
            "DOCX".parse::<InputFormat>().map_err(|e| e.to_string()),
            Err("unsupported input format: \"DOCX\"".to_owned())
        );
    }

    #[test]
    fn unknown_output_format_name_is_an_error() {
        assert_eq!(
            "json".parse::<OutputFormat>().map_err(|e| e.to_string()),
            Err("unsupported output format: \"json\"".to_owned())
        );
    }

    #[test]
    fn strip_bom_empty_string() {
        assert_eq!(strip_bom(""), "");
    }

    #[test]
    fn strip_bom_no_bom() {
        assert_eq!(strip_bom("hello"), "hello");
    }

    #[test]
    fn strip_bom_with_bom() {
        assert_eq!(strip_bom("\u{FEFF}hello"), "hello");
    }

    #[test]
    fn strip_bom_bom_only() {
        assert_eq!(strip_bom("\u{FEFF}"), "");
    }

    #[cfg(feature = "docx")]
    #[test]
    fn detect_input_format_recognizes_docx() {
        use std::path::Path;
        assert_eq!(
            detect_input_format(Path::new("a.docx")),
            Some(InputFormat::Docx)
        );
        assert_eq!(
            detect_input_format(Path::new("a.DOCX")),
            Some(InputFormat::Docx)
        );
        assert_eq!(
            detect_input_format(Path::new("a.DocX")),
            Some(InputFormat::Docx)
        );
    }

    #[cfg(feature = "odt")]
    #[test]
    fn detect_input_format_recognizes_odt() {
        assert_eq!(
            detect_input_format(Path::new("a.ODT")),
            Some(InputFormat::Odt)
        );
    }

    #[cfg(feature = "markdown-writer")]
    #[test]
    fn detect_output_format_md_returns_markdown() {
        assert_eq!(
            detect_output_format(Path::new("foo.md")),
            Some(OutputFormat::Markdown)
        );
    }

    #[cfg(feature = "markdown-writer")]
    #[test]
    fn detect_output_format_markdown_returns_markdown() {
        assert_eq!(
            detect_output_format(Path::new("foo.markdown")),
            Some(OutputFormat::Markdown)
        );
    }

    #[cfg(feature = "markdown-writer")]
    #[test]
    fn detect_output_format_md_uppercase_returns_markdown() {
        assert_eq!(
            detect_output_format(Path::new("foo.MD")),
            Some(OutputFormat::Markdown)
        );
    }

    #[cfg(feature = "markdown")]
    #[test]
    fn detect_input_format_md_still_works() {
        assert_eq!(
            detect_input_format(Path::new("foo.md")),
            Some(InputFormat::Markdown)
        );
    }
}

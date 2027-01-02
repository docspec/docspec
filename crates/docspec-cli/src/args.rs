use std::path::PathBuf;

use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use clap::{Parser, Subcommand, ValueEnum};

/// Exit-status list for `--help`. Keep in step with `EXIT_STATUS_ROFF` in
/// `build.rs` and the README's "Exit status" table.
const EXIT_STATUS_HELP: &str = "Exit status:\n  0   success\n  2   command used incorrectly (usage, bad flag or value, format not given)\n  65  the input document is malformed or cannot be converted\n  66  the input file does not exist or is a directory\n  69  the HTTP server cannot listen on the given address\n  70  internal DocSpec error\n  71  the operating system refused a resource\n  73  the output file cannot be created\n  74  I/O failed while reading or writing\n  77  permission denied\n\nCodes above 2 follow <sysexits.h>.";

/// `DocSpec`: streaming document conversion.
#[derive(Parser, Debug)]
#[command(
    name = "docspec",
    // Pin the usage line; clap otherwise prints argv[0] (`docspec.exe` on Windows).
    bin_name = "docspec",
    version,
    about = "Streaming document conversion CLI",
    subcommand_required = true,
    arg_required_else_help = true,
    after_long_help = EXIT_STATUS_HELP
)]
pub struct Cli {
    /// Selected top-level subcommand.
    #[command(subcommand)]
    pub command: Commands,
}

/// Top-level subcommands for `docspec`.
#[derive(Subcommand, Debug)]
#[non_exhaustive]
pub enum Commands {
    /// Convert documents between formats.
    #[command(
        long_about = "Convert documents between formats using a streaming event pipeline.\n\nInput: Markdown and DOCX are supported. DOCX preserves headings, tables, lists, hyperlinks, images, run styles, and colors. Known DOCX losses include vertical cell merges, comments, footnotes, headers and footers, document metadata, tracked deletions, and field-code hyperlinks. HTML input is experimental and preserves only <p> elements and their text; all other tags are dropped. ODT input is experimental and preserves only paragraphs, headings, and their text; styles, links, and images are dropped.\n\nOutput: BlockNote JSON is supported. HTML, oxa.dev JSON, Pandoc native, and Markdown outputs are experimental and silently drop structure they cannot express.",
        after_long_help = EXIT_STATUS_HELP
    )]
    Convert(ConvertArgs),
    /// Run the HTTP API server.
    #[cfg(feature = "http")]
    Http(HttpArgs),
}

/// Arguments for the `convert` subcommand.
#[derive(clap::Args, Debug)]
pub struct ConvertArgs {
    /// When to use colors.
    ///
    /// `always` and `never` override `NO_COLOR`. `auto` disables color when
    /// `NO_COLOR` is set to a non-empty value or stderr is not a terminal.
    #[arg(long, value_name = "WHEN", default_value = "auto")]
    pub color: ColorChoice,

    /// Input format (auto-detected from extension if omitted).
    #[arg(short, long, value_parser = input_format_parser())]
    pub from: Option<docspec::InputFormat>,

    /// Input file (use `-` or omit for stdin).
    #[arg(value_name = "FILE")]
    pub input: Option<PathBuf>,

    /// Output file (stdout if omitted).
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,

    /// Output format (auto-detected from extension if omitted).
    #[arg(short, long, value_parser = output_format_parser())]
    pub to: Option<docspec::OutputFormat>,
}

/// Arguments for the `http` subcommand.
#[cfg(feature = "http")]
#[derive(clap::Args, Debug, Clone)]
#[non_exhaustive]
pub struct HttpArgs {
    /// Host to bind to.
    #[arg(long, default_value = "127.0.0.1")]
    pub host: String,
    /// Port to bind to.
    #[arg(long, default_value_t = 3000)]
    pub port: u16,
}

/// Color output choice.
#[derive(Clone, Copy, Debug, ValueEnum)]
#[non_exhaustive]
pub enum ColorChoice {
    /// Always use colors.
    #[value(name = "always")]
    Always,

    /// Automatically detect color support.
    #[value(name = "auto")]
    Auto,

    /// Never use colors.
    #[value(name = "never")]
    Never,
}

/// Parses `--from`. The names come from [`docspec::InputFormat`]; only the help text lives here.
fn input_format_parser() -> impl TypedValueParser<Value = docspec::InputFormat> {
    let values: Vec<PossibleValue> = docspec::InputFormat::ALL
        .iter()
        .map(|&format| PossibleValue::new(format.name()).help(input_format_help(format)))
        .collect();
    PossibleValuesParser::new(values).try_map(|name| name.parse::<docspec::InputFormat>())
}

/// One-line `--help` description of an input format.
const fn input_format_help(format: docspec::InputFormat) -> &'static str {
    match format {
        docspec::InputFormat::Docx => {
            "DOCX — supported: headings, tables, lists, hyperlinks, images, run styles"
        }
        docspec::InputFormat::Html => {
            "HTML — EXPERIMENTAL: `<p>` and its text only; all other tags are dropped"
        }
        docspec::InputFormat::Markdown => {
            "Markdown — supported: `CommonMark` plus GFM tables and strikethrough"
        }
        docspec::InputFormat::Odt => {
            "ODT — experimental: only paragraphs, headings, and their text are read"
        }
        _ => "",
    }
}

/// Parses `--to`. The names come from [`docspec::OutputFormat`]; only the help text lives here.
fn output_format_parser() -> impl TypedValueParser<Value = docspec::OutputFormat> {
    let values: Vec<PossibleValue> = docspec::OutputFormat::ALL
        .iter()
        .map(|&format| PossibleValue::new(format.name()).help(output_format_help(format)))
        .collect();
    PossibleValuesParser::new(values).try_map(|name| name.parse::<docspec::OutputFormat>())
}

/// One-line `--help` description of an output format.
const fn output_format_help(format: docspec::OutputFormat) -> &'static str {
    match format {
        docspec::OutputFormat::Blocknote => {
            "`BlockNote` JSON — supported: headings, lists, tables, links, images, styles"
        }
        docspec::OutputFormat::Html => {
            "HTML5 — EXPERIMENTAL: paragraphs, headings and thematic breaks, text only; lists, tables, links and images are silently dropped"
        }
        docspec::OutputFormat::Oxa => {
            "`oxa.dev` JSON — EXPERIMENTAL: paragraphs, headings, thematic breaks, bold, italic, subscript and superscript only; lists, tables, links and images are silently dropped"
        }
        docspec::OutputFormat::PandocNative => {
            "Pandoc native — EXPERIMENTAL: paragraphs, headings, styles and code only; no lists, tables, links or images"
        }
        docspec::OutputFormat::Markdown => {
            "Markdown — EXPERIMENTAL: paragraphs and headings only, text only"
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::infallible_destructuring_match)]
    use super::*;

    #[test]
    fn clap_rejects_blocknote_as_input() {
        let result = Cli::try_parse_from(["docspec", "convert", "--from", "blocknote", "x.md"]);
        assert!(
            result.is_err(),
            "blocknote should not be a valid input format"
        );
    }

    #[test]
    fn clap_accepts_markdown_as_output() {
        let result = Cli::try_parse_from(["docspec", "convert", "--to", "markdown", "x.md"]);
        assert!(
            result.is_ok(),
            "markdown should be a valid output format, got error: {:?}",
            result.as_ref().err()
        );
        let cli = result.unwrap_or_else(|_| std::process::abort());
        let args = match cli.command {
            Commands::Convert(args) => args,
            #[cfg(feature = "http")]
            Commands::Http(_) => std::process::abort(),
        };
        assert!(
            matches!(args.to, Some(docspec::OutputFormat::Markdown)),
            "expected docspec::OutputFormat::Markdown, got {:?}",
            args.to
        );
    }

    #[test]
    fn clap_accepts_html_as_output_format() {
        let result = Cli::try_parse_from(["docspec", "convert", "--to", "html", "x.md"]);
        assert!(
            result.is_ok(),
            "html should be a valid output format, got error: {:?}",
            result.as_ref().err()
        );
        let cli = result.unwrap_or_else(|_| std::process::abort());
        let args = match cli.command {
            Commands::Convert(args) => args,
            #[cfg(feature = "http")]
            Commands::Http(_) => std::process::abort(),
        };
        assert!(
            matches!(args.to, Some(docspec::OutputFormat::Html)),
            "expected docspec::OutputFormat::Html, got {:?}",
            args.to
        );
    }

    #[test]
    fn clap_accepts_oxa_as_output_format() {
        let result = Cli::try_parse_from(["docspec", "convert", "--to", "oxa", "x.md"]);
        assert!(
            result.is_ok(),
            "oxa should be a valid output format, got error: {:?}",
            result.as_ref().err()
        );
        let cli = result.unwrap_or_else(|_| std::process::abort());
        let args = match cli.command {
            Commands::Convert(args) => args,
            #[cfg(feature = "http")]
            Commands::Http(_) => std::process::abort(),
        };
        assert!(
            matches!(args.to, Some(docspec::OutputFormat::Oxa)),
            "expected docspec::OutputFormat::Oxa, got {:?}",
            args.to
        );
    }

    #[test]
    fn clap_accepts_pandoc_native_as_output_format() {
        let result = Cli::try_parse_from(["docspec", "convert", "--to", "pandoc-native", "x.md"]);
        assert!(
            result.is_ok(),
            "pandoc-native should be a valid output format, got error: {:?}",
            result.as_ref().err()
        );
        let cli = result.unwrap_or_else(|_| std::process::abort());
        let args = match cli.command {
            Commands::Convert(args) => args,
            #[cfg(feature = "http")]
            Commands::Http(_) => std::process::abort(),
        };
        assert!(
            matches!(args.to, Some(docspec::OutputFormat::PandocNative)),
            "expected docspec::OutputFormat::PandocNative, got {:?}",
            args.to
        );
    }
}

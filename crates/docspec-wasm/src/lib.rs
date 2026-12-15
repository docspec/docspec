//! WebAssembly bindings for the `DocSpec` document conversion library.
//!
//! One entry point, [`convert`], runs any compiled-in reader into any compiled-in
//! writer. The whole input and the whole output live in WebAssembly memory for the
//! duration of the call; this is the thin binding, not a constant-memory one.

use std::io::Cursor;

use wasm_bindgen::prelude::*;

/// Converts `input` from the format named `from` to the format named `to`.
///
/// The names are those of [`docspec::InputFormat::name`] and
/// [`docspec::OutputFormat::name`]. Empty headings, block quotes and paragraphs are
/// dropped, as the CLI and the HTTP server do.
///
/// This is [`convert`] without the JavaScript error type, so it also runs natively.
///
/// # Errors
///
/// Returns `Err` if a format name is unknown, or if reading `input` or writing the
/// output fails.
pub fn convert_bytes(input: Vec<u8>, from: &str, to: &str) -> docspec::Result<Vec<u8>> {
    // Both names are parsed before the reader opens the input: a bad name wins over a bad document.
    let input_format: docspec::InputFormat = from.parse()?;
    let output_format: docspec::OutputFormat = to.parse()?;
    let reader = docspec::AnyReader::from_reader(input_format, Cursor::new(input))?;
    let mut output = Vec::new();
    let sink = docspec::AnyWriter::new(output_format, &mut output);
    docspec_core::pipe(docspec_core::SkipEmptyBlocks::new(reader), sink)?;
    Ok(output)
}

/// Converts a document held in a `Uint8Array` and returns the output bytes.
///
/// `from` is `docx`, `html`, `markdown` or `odt`; `to` is `blocknote`, `html`,
/// `oxa`, `pandoc-native` or `markdown`. Every writer emits UTF-8 text.
///
/// # Errors
///
/// Throws a JavaScript `Error` carrying the conversion error's message.
#[wasm_bindgen]
pub fn convert(input: Vec<u8>, from: &str, to: &str) -> core::result::Result<Vec<u8>, JsError> {
    convert_bytes(input, from, to).map_err(|error| JsError::new(&error.to_string()))
}

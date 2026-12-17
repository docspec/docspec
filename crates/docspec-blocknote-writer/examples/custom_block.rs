//! Converts HTML with a custom element to a `BlockNote` document that uses a
//! custom block, the schema-extension round trip end to end.
//!
//! Run with `cargo run -p docspec-blocknote-writer --example custom_block`.

use std::io::Write as _;

use docspec_blocknote_writer::{BlockNoteWriter, CustomBlock};
use docspec_html_reader::HtmlReader;

const HTML: &str = concat!(
    "<p>Before deploying:</p>",
    r#"<x-alert type="warning">Back up the database first.</x-alert>"#,
    "<p>Then run the migration.</p>",
);

fn main() -> Result<(), Box<dyn core::error::Error>> {
    // Reader side: `<x-alert>` enters the event stream as the custom block "alert".
    let reader = HtmlReader::from_str(HTML).with_custom_element("x-alert", "alert");

    // Writer side: the editor's schema has an `alert` block with inline content,
    // so the custom block "alert" is emitted as one. Without this registration
    // the alert's text would come out as a plain paragraph.
    let mut stdout = std::io::stdout().lock();
    let writer =
        BlockNoteWriter::new(&mut stdout).with_custom_block("alert", CustomBlock::inline("alert"));

    docspec_core::pipe(reader, writer)?;
    writeln!(stdout)?;
    Ok(())
}

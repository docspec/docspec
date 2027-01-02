//! Tracing subscriber initialization.

use std::io::IsTerminal as _;

use tracing::Subscriber;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::{layer::SubscriberExt as _, util::SubscriberInitExt as _, Layer};

/// The INFO-level log layer for `writer`.
///
/// On a terminal this is the multi-line pretty format. Anywhere else (a pipe,
/// a file, a container log) every event is one line without ANSI colour codes,
/// so a log collector stores it as one searchable record.
fn fmt_layer<S, W>(writer: W, is_terminal: bool) -> Box<dyn Layer<S> + Send + Sync>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    let layer = tracing_subscriber::fmt::layer().with_writer(writer);
    let level = tracing::level_filters::LevelFilter::INFO;
    if is_terminal {
        // Colour stays at the library default here, which honours `NO_COLOR`.
        layer.pretty().with_filter(level).boxed()
    } else {
        layer.with_ansi(false).with_filter(level).boxed()
    }
}

/// Installs a hardcoded tracing subscriber writing to stderr at INFO level:
/// pretty format on a terminal, one line per event without colour otherwise.
///
/// # Panics
///
/// Panics if a global subscriber has already been installed. In tests, use [`try_init`] instead.
#[inline]
pub fn init() {
    let fmt = fmt_layer(std::io::stderr, std::io::stderr().is_terminal());

    #[cfg(feature = "sentry")]
    tracing_subscriber::registry()
        .with(fmt)
        .with(crate::telemetry::tracing_layer())
        .init();

    #[cfg(not(feature = "sentry"))]
    tracing_subscriber::registry().with(fmt).init();
}

/// Installs the tracing subscriber, returning an error if one is already set.
///
/// Use this in tests to avoid panics from double-initialization.
///
/// # Errors
///
/// Returns [`Err`] if a global subscriber has already been installed.
#[inline]
pub fn try_init() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fmt = fmt_layer(std::io::stderr, std::io::stderr().is_terminal());

    #[cfg(feature = "sentry")]
    return tracing_subscriber::registry()
        .with(fmt)
        .with(crate::telemetry::tracing_layer())
        .try_init()
        .map_err(Into::into);

    #[cfg(not(feature = "sentry"))]
    tracing_subscriber::registry()
        .with(fmt)
        .try_init()
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use tracing_subscriber::layer::SubscriberExt as _;

    use super::fmt_layer;

    /// An in-memory log destination shared between the layer and the test.
    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl Write for Buffer {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .map_err(|_poisoned| std::io::Error::other("log buffer poisoned"))?
                .extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn non_terminal_output_is_one_plain_line_per_event() {
        let buffer = Buffer::default();
        let writer = buffer.clone();
        let subscriber =
            tracing_subscriber::registry().with(fmt_layer(move || writer.clone(), false));
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(answer = 42, "hello");
            tracing::debug!("below the INFO level");
        });

        let output = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
        // The line starts with a timestamp, which changes on every run.
        let (_timestamp, rest) = output.split_once(' ').unwrap();
        assert_eq!(
            rest,
            " INFO docspec_http::tracing_init::tests: hello answer=42\n"
        );
    }

    /// Removes ANSI colour sequences (`ESC [ ... m`), which the terminal layer
    /// writes or not depending on `NO_COLOR` and the `ansi` feature.
    fn strip_ansi(text: &str) -> String {
        let mut plain = String::new();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '\u{1b}' {
                chars.by_ref().find(|&end| end == 'm');
            } else {
                plain.push(c);
            }
        }
        plain
    }

    #[test]
    fn terminal_output_is_the_multi_line_pretty_format() {
        let buffer = Buffer::default();
        let writer = buffer.clone();
        let subscriber =
            tracing_subscriber::registry().with(fmt_layer(move || writer.clone(), true));
        let line = line!() + 2;
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(answer = 42, "hello");
            tracing::debug!("below the INFO level");
        });

        let output = strip_ansi(&String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap());
        // The first line is an indented timestamp, which changes on every run.
        let (indent, rest) = output.split_at(2);
        assert_eq!(indent, "  ");
        let (_timestamp, rest) = rest.split_once(' ').unwrap();
        assert_eq!(
            rest,
            format!(
                " INFO docspec_http::tracing_init::tests: hello, answer: 42\n    at {}:{line}\n\n",
                file!()
            )
        );
    }
}

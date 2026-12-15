//! Document conversion request handlers.

#[cfg(feature = "posthog")]
mod analytics;

use axum::{
    body::{Body, Bytes},
    http::{header, HeaderMap, HeaderValue, Response, StatusCode},
    response::IntoResponse,
};
use docspec::{InputFormat, OutputFormat};
use docspec_core::EventSource;

use crate::{
    discovery::ConversionFormats,
    error::{HttpError, InputProblem, Problem},
    format, mime_parser,
};

enum Utf8Prevalidation {
    Required,
    SkippedBinary,
    SkippedFutureFormat,
}

/// Handle `OPTIONS /conversion` — returns allowed methods.
#[utoipa::path(
    options,
    path = "/conversion",
    tag = "conversion",
    summary = "List the methods `/conversion` allows",
    description = "Answers with the `Allow` header and no body.",
    responses((
        status = 204,
        description = "The allowed methods.",
        headers(("Allow" = String, description = "Methods allowed on `/conversion`.")),
    )),
)]
#[inline]
pub async fn options_conversion() -> impl IntoResponse {
    (
        StatusCode::NO_CONTENT,
        [(
            header::ALLOW,
            HeaderValue::from_static(format::ALLOW_CONVERSION),
        )],
    )
}

/// Handle `GET /conversion` — list the supported input and output media types.
///
/// Returns 200 with `Content-Type: application/json` and a body holding the
/// server `version`, the `inputs` accepted on `Content-Type` and the `outputs`
/// accepted on `Accept`.
///
/// # Errors
///
/// Returns [`HttpError::Internal`] if the body cannot be serialized.
#[utoipa::path(
    get,
    path = "/conversion",
    tag = "conversion",
    summary = "List the supported media types",
    description = "The media types `POST /conversion` accepts on `Content-Type` (`inputs`) and \
                   `Accept` (`outputs`), and the server version.",
    responses(
        (status = 200, description = "Supported media types.", body = ConversionFormats, content_type = "application/json"),
        (status = 500, description = "The response could not be built.", body = Problem, content_type = "application/problem+json"),
    ),
)]
#[inline]
pub async fn get_conversion() -> Result<impl IntoResponse, HttpError> {
    let body = ConversionFormats::current()
        .to_json()
        .map_err(HttpError::internal)?;
    Ok((
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        )],
        body,
    ))
}

/// Handle `POST /conversion` — convert markdown or HTML to `BlockNote` JSON, HTML, `oxa.dev` JSON, or Pandoc native.
///
/// The input reader is selected by the request's `Content-Type` header (see
/// [`crate::mime_parser::validate_content_type`]). The output writer is
/// selected by the request's `Accept` header (see
/// [`crate::mime_parser::negotiate_accept`]).
///
/// The request body is buffered, then converted to completion inside
/// `spawn_blocking`, then returned in a single response. Conversion errors
/// surface as 422 (parse / sink errors) or 500 (finalize errors) **before**
/// any response body is sent — no truncated `200 OK` on failure.
///
/// `request_id` is accepted as `Option<Extension<RequestId>>` so the handler
/// remains usable for downstream consumers that mount it standalone without
/// the [`tower_http::request_id::SetRequestIdLayer`]. When the extension is
/// absent, the `request_id` field is **omitted** from the structured
/// `conversion_completed` event rather than logged as an empty string —
/// "no correlation id supplied" is a distinct state from "supplied empty".
/// The same treatment applies to `trace_id`, which is only set when the
/// upstream `X-Trace-ID` header is present.
///
/// Conversion outcome metrics are recorded with intentionally different scopes:
///
/// - `docspec_conversions_total` and `docspec_conversion_duration_seconds` are
///   recorded for **every** request to this endpoint — including early
///   validation failures — so that all outcomes are visible in dashboards.
/// - `docspec_http_request_body_bytes` is recorded only after `Content-Type`
///   and `Accept` validation pass and the body is confirmed non-empty.
/// - `docspec_conversion_output_bytes` is recorded only on successful
///   conversions (failed conversions produce no output).
///
/// # Errors
///
/// Returns [`HttpError`] when request headers or body are invalid, the
/// conversion fails, or the response cannot be constructed.
// The request and success media types are filled in from the MIME tables by
// `crate::openapi`, so they are not repeated here.
#[utoipa::path(
    post,
    path = "/conversion",
    tag = "conversion",
    summary = "Convert a document",
    description = "`Content-Type` selects the reader and `Accept` selects the writer, from the \
                   media types of the 200 response or their aliases. The supported type with the \
                   highest `q` weight wins, ties go to list order, and `q=0` excludes a type. A \
                   missing `Accept`, `*/*` or `application/*` selects BlockNote JSON.",
    responses(
        (status = 200, description = "The converted document, in the negotiated output format."),
        (status = 400, description = "The body is empty, or is not valid UTF-8 for a text input.", body = Problem, content_type = "application/problem+json"),
        (status = 406, description = "No acceptable output format in `Accept`.", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "Missing or unsupported `Content-Type`.", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The document could not be converted; `type` says why.", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected server error.", body = Problem, content_type = "application/problem+json"),
    ),
)]
#[inline]
pub async fn post_conversion(
    request_id: Option<axum::extract::Extension<tower_http::request_id::RequestId>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response<Body>, HttpError> {
    let input_mime_label = crate::mime_parser::bucket_input_mime(headers.get(header::CONTENT_TYPE));
    let trace_id_owned: Option<String> = headers
        .get(axum::http::HeaderName::from_static("x-trace-id"))
        .and_then(|header_value| header_value.to_str().ok())
        .map(str::to_owned);
    let body_len_for_logging = body.len();

    let conversion_start = std::time::Instant::now();
    let outcome = do_conversion(input_mime_label, headers, body).await;
    let conversion_duration = conversion_start.elapsed();
    let conversion_duration_secs = conversion_duration.as_secs_f64();
    let conversion_duration_ms =
        u64::try_from(conversion_duration.as_millis().min(u128::from(u64::MAX)))
            .unwrap_or(u64::MAX);

    let (response_or_error, output_bytes, chosen_format) = match outcome {
        Ok((response, bytes, format)) => (Ok(response), bytes, Some(format)),
        Err(http_error) => (Err(http_error), 0, None),
    };
    let conversion_ok = response_or_error.is_ok();
    let output_mime_label = crate::mime_parser::bucket_output_mime(chosen_format);

    let (result_label, error_class_label) = match &response_or_error {
        Ok(_) => (
            crate::metrics::RESULT_SUCCESS,
            crate::metrics::ERROR_CLASS_NONE,
        ),
        Err(http_error) => (http_error.result_class(), http_error.error_class()),
    };

    metrics::counter!(
        crate::metrics::METRIC_CONVERSIONS_TOTAL,
        crate::metrics::LABEL_RESULT => result_label,
        crate::metrics::LABEL_ERROR_CLASS => error_class_label,
        crate::metrics::LABEL_INPUT_MIME_TYPE => input_mime_label,
        crate::metrics::LABEL_OUTPUT_MIME_TYPE => output_mime_label,
    )
    .increment(1);

    metrics::histogram!(
        crate::metrics::METRIC_CONVERSION_DURATION_SECONDS,
        crate::metrics::LABEL_RESULT => result_label,
        crate::metrics::LABEL_INPUT_MIME_TYPE => input_mime_label,
        crate::metrics::LABEL_OUTPUT_MIME_TYPE => output_mime_label,
    )
    .record(conversion_duration_secs);

    if conversion_ok {
        // Reason: u64 → f64 is lossy at extreme values but bounded by realistic output sizes.
        #[allow(clippy::cast_precision_loss, clippy::as_conversions)]
        let output_bytes_f64 = output_bytes as f64;
        metrics::histogram!(
            crate::metrics::METRIC_CONVERSION_OUTPUT_BYTES,
            crate::metrics::LABEL_INPUT_MIME_TYPE => input_mime_label,
            crate::metrics::LABEL_OUTPUT_MIME_TYPE => output_mime_label,
        )
        .record(output_bytes_f64);
    }

    let request_id_opt: Option<&str> = request_id
        .as_ref()
        .and_then(|axum::extract::Extension(req_id)| req_id.header_value().to_str().ok());
    tracing::info!(
        event = "conversion_completed",
        result = result_label,
        error_class = error_class_label,
        input_mime_type = input_mime_label,
        output_mime_type = output_mime_label,
        input_bytes = body_len_for_logging,
        output_bytes,
        duration_ms = conversion_duration_ms,
        request_id = request_id_opt,
        trace_id = trace_id_owned.as_deref(),
    );

    #[cfg(feature = "posthog")]
    analytics::record_completion(analytics::CompletionContext {
        request_id_opt,
        result_label,
        error_class_label,
        input_mime_label,
        output_mime_label,
        body_len_for_logging,
        output_bytes,
        conversion_duration_ms,
        trace_id_owned: &trace_id_owned,
    });

    response_or_error
}

/// Drives `reader` through [`docspec_core::SkipEmptyBlocks`] into `sink` with
/// [`docspec_core::pipe`], which also finishes the sink, and classifies any
/// failure by error kind.
///
/// Generic over the source so tests can inject a stream the real readers never
/// produce.
fn run_conversion<R, W>(reader: R, sink: docspec::AnyWriter<W>) -> Result<(), HttpError>
where
    R: EventSource,
    W: std::io::Write,
{
    docspec_core::pipe(docspec_core::SkipEmptyBlocks::new(reader), sink)
        .map_err(classify_conversion_error)
}

/// Maps a conversion failure to an HTTP status by *what* failed, not by
/// which call returned it.
///
/// `InvalidSequence` means a reader emitted an event stream that violates the
/// well-formedness rules, which can only be a `DocSpec` defect, so it is a
/// `500` whose cause stays out of the response. Every other kind carries
/// caller-derived data (a parser error, a dangling relationship) and is a
/// `422` with the message as `detail`. `Io` is included: in this handler the input is an
/// in-memory `Cursor` and the output a `Vec<u8>`, both infallible, so the only
/// reachable `Io` is a media part missing from the caller's ZIP.
fn classify_conversion_error(error: docspec_core::Error) -> HttpError {
    if matches!(error, docspec_core::Error::InvalidSequence { .. }) {
        tracing::warn!(error = %error, "conversion violated the event contract");
        return HttpError::internal(error);
    }
    tracing::debug!(error = %error, "conversion rejected the input");
    let kind = match error {
        docspec_core::Error::Parse { .. } | docspec_core::Error::Json { .. } => {
            InputProblem::Malformed
        }
        _ => InputProblem::Unsupported,
    };
    HttpError::Unprocessable {
        detail: error.to_string(),
        kind,
    }
}

/// Perform the actual validation and conversion without recording outcome metrics.
///
/// Body size is recorded here because it is only known after header validation
/// succeeds and the body is confirmed non-empty.
async fn do_conversion(
    input_mime_label: &'static str,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(Response<Body>, u64, OutputFormat), HttpError> {
    let input_format = mime_parser::validate_content_type(headers.get(header::CONTENT_TYPE))?;
    let output_format = mime_parser::negotiate_accept(headers.get(header::ACCEPT))?;

    if body.is_empty() {
        return Err(HttpError::EmptyBody);
    }

    // Reason: Body sizes are bounded by request memory and never approach the 2^53
    // f64 precision limit, so the cast is exact in practice. The Prometheus histogram
    // API requires f64; usize has no native lossless f64 conversion. Workspace
    // clippy bans both lints below as a general policy; this is the single
    // documented false-positive exception for bounded numeric metric recording.
    #[allow(clippy::cast_precision_loss, clippy::as_conversions)]
    let body_len_bytes = body.len() as f64;
    metrics::histogram!(
        crate::metrics::METRIC_HTTP_REQUEST_BODY_BYTES,
        crate::metrics::LABEL_INPUT_MIME_TYPE => input_mime_label,
    )
    .record(body_len_bytes);

    let utf8_prevalidation = match input_format {
        InputFormat::Markdown | InputFormat::Html => Utf8Prevalidation::Required,
        InputFormat::Docx | InputFormat::Odt => {
            // Binary format; UTF-8 prevalidation does not apply.
            Utf8Prevalidation::SkippedBinary
        }
        _ => {
            // Future InputFormat variants. Conservative policy: skip UTF-8
            // prevalidation and let the reader surface its own error.
            // Update this arm deliberately when a new format is added.
            Utf8Prevalidation::SkippedFutureFormat
        }
    };

    if matches!(utf8_prevalidation, Utf8Prevalidation::Required) {
        core::str::from_utf8(&body).map_err(|_error| {
            tracing::debug!("request body is not valid UTF-8");
            HttpError::BodyNotUtf8
        })?;
    }

    let join_result = tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, u64), HttpError> {
        let mut output_buffer = Vec::new();
        let body_vec: Vec<u8> = body.into();
        let reader = docspec::AnyReader::from_reader(input_format, std::io::Cursor::new(body_vec))
            .map_err(classify_conversion_error)?;
        run_conversion(
            reader,
            docspec::AnyWriter::new(output_format, &mut output_buffer),
        )?;

        // Capture byte count before output_buffer is consumed by Body::from.
        // u64::try_from is lossless on 64-bit targets (usize ≤ u64::MAX).
        let output_bytes = u64::try_from(output_buffer.len()).map_err(|conversion_error| {
            tracing::warn!(error = ?conversion_error, "output size exceeded u64 range");
            HttpError::internal(conversion_error)
        })?;
        Ok((output_buffer, output_bytes))
    })
    .await;

    let content_type = match output_format {
        // JSON media types take no charset parameter (RFC 8259 §11); text ones do.
        OutputFormat::Html => HeaderValue::from_static("text/html; charset=utf-8"),
        OutputFormat::Oxa => HeaderValue::from_static(crate::mime::MIME_OXA),
        OutputFormat::PandocNative => {
            HeaderValue::from_static("application/vnd.pandoc.native; charset=utf-8")
        }
        // BlockNote, and any future variant until it is added above explicitly
        // (`OutputFormat` is `#[non_exhaustive]`, so a wildcard arm is required).
        _ => HeaderValue::from_static(crate::mime::MIME_BLOCKNOTE),
    };

    match join_result {
        Ok(Ok((output, output_bytes))) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type)
            .body(Body::from(output))
            .map(|response| (response, output_bytes, output_format))
            .map_err(|error| {
                tracing::warn!(error = ?error, "failed to build conversion response");
                HttpError::internal(error)
            }),
        Ok(Err(http_error)) => Err(http_error),
        Err(join_error) => {
            tracing::warn!(error = ?join_error, "spawn_blocking join failed");
            Err(HttpError::internal(join_error))
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use docspec_core::{Error, Event, EventSource, Result};

    use super::{classify_conversion_error, run_conversion};
    use crate::error::{HttpError, InputProblem};
    use docspec::{AnyWriter, OutputFormat};

    /// Yields the given events, then `terminal` (an `Ok(None)` end of stream or
    /// an error), the way a reader would.
    struct FakeSource {
        events: std::vec::IntoIter<Event>,
        terminal: Option<Error>,
    }

    impl FakeSource {
        fn new(events: Vec<Event>, terminal: Option<Error>) -> Self {
            Self {
                events: events.into_iter(),
                terminal,
            }
        }
    }

    impl EventSource for FakeSource {
        fn next_event(&mut self) -> Result<Option<Event>> {
            if let Some(event) = self.events.next() {
                return Ok(Some(event));
            }
            self.terminal.take().map_or(Ok(None), Err)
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
            content: content.to_owned(),
        }
    }

    fn invalid_sequence() -> Error {
        Error::InvalidSequence {
            expected: "EndParagraph".to_owned(),
            found: "EndDocument".to_owned(),
            message: "paragraph left open".to_owned(),
        }
    }

    fn unprocessable(error: HttpError) -> (InputProblem, String) {
        match error {
            HttpError::Unprocessable { detail, kind } => (kind, detail),
            other => panic!("expected Unprocessable, got {other:?}"),
        }
    }

    fn internal(error: HttpError) -> String {
        match error {
            HttpError::Internal { source } => source.to_string(),
            other => panic!("expected Internal, got {other:?}"),
        }
    }

    #[test]
    fn invalid_sequence_is_internal() {
        assert_eq!(
            internal(classify_conversion_error(invalid_sequence())),
            "invalid event sequence: expected EndParagraph, found EndDocument: paragraph left open"
                .to_owned()
        );
    }

    #[test]
    fn parse_error_is_unprocessable_with_message() {
        let error = Error::Parse {
            message: "unexpected EOF inside <w:body>".to_owned(),
            position: None,
        };
        assert_eq!(
            unprocessable(classify_conversion_error(error)),
            (
                InputProblem::Malformed,
                "parse error: unexpected EOF inside <w:body>".to_owned()
            )
        );
    }

    #[test]
    fn json_error_is_unprocessable_with_message() {
        let error = Error::Json {
            message: "cannot finish: open containers remain".to_owned(),
            position: None,
        };
        assert_eq!(
            unprocessable(classify_conversion_error(error)),
            (
                InputProblem::Malformed,
                "JSON error: cannot finish: open containers remain".to_owned()
            )
        );
    }

    #[test]
    fn other_error_is_unprocessable_verbatim() {
        let error = Error::Other {
            message: "asset not found: rId9".to_owned(),
        };
        assert_eq!(
            unprocessable(classify_conversion_error(error)),
            (
                InputProblem::Unsupported,
                "asset not found: rId9".to_owned()
            )
        );
    }

    #[test]
    fn io_error_is_unprocessable_with_message() {
        let error = Error::Io {
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "media/image1.png"),
        };
        assert_eq!(
            unprocessable(classify_conversion_error(error)),
            (
                InputProblem::Unsupported,
                "I/O error: media/image1.png".to_owned()
            )
        );
    }

    #[test]
    fn reader_contract_violation_is_internal() {
        let mut out = Vec::new();
        let source = FakeSource::new(vec![start_document()], Some(invalid_sequence()));
        let result = run_conversion(source, AnyWriter::new(OutputFormat::Blocknote, &mut out));
        assert_eq!(
            internal(result.unwrap_err()),
            "invalid event sequence: expected EndParagraph, found EndDocument: paragraph left open"
                .to_owned()
        );
    }

    #[test]
    fn reader_parse_error_is_unprocessable() {
        let mut out = Vec::new();
        let source = FakeSource::new(
            vec![start_document(), start_paragraph(), text("partial")],
            Some(Error::Parse {
                message: "unexpected EOF inside <w:p>".to_owned(),
                position: None,
            }),
        );
        let result = run_conversion(source, AnyWriter::new(OutputFormat::Blocknote, &mut out));
        assert_eq!(
            unprocessable(result.unwrap_err()),
            (
                InputProblem::Malformed,
                "parse error: unexpected EOF inside <w:p>".to_owned()
            )
        );
    }

    #[test]
    fn malformed_stream_rejected_by_sink_is_internal() {
        // The reader is "well-formed" from its own point of view; the stack
        // tracker inside AnyWriter is what detects the violation.
        let mut out = Vec::new();
        let source = FakeSource::new(vec![Event::EndParagraph], None);
        let result = run_conversion(source, AnyWriter::new(OutputFormat::Blocknote, &mut out));
        assert_eq!(
            internal(result.unwrap_err()),
            "invalid event sequence: expected StartDocument, found EndParagraph: event received before StartDocument".to_owned()
        );
    }

    #[test]
    fn stream_that_never_starts_or_finishes_the_document_is_internal_for_every_format() {
        // A reader that emits nothing, skips StartDocument, or stops before
        // EndDocument has broken the event contract, whichever writer receives
        // the stream.
        let cases = [
            (
                Vec::new(),
                "invalid event sequence: expected EndDocument, found end of stream: \
                 stream ended before EndDocument",
            ),
            (
                vec![text("orphan")],
                "invalid event sequence: expected StartDocument, found Text { content: \"orphan\" }: \
                 event received before StartDocument",
            ),
            (
                vec![start_document(), start_paragraph(), text("x")],
                "invalid event sequence: expected EndDocument, found end of stream: \
                 stream ended before EndDocument",
            ),
        ];
        for (events, expected) in cases {
            for format in [
                OutputFormat::Blocknote,
                OutputFormat::Html,
                OutputFormat::Markdown,
                OutputFormat::Oxa,
                OutputFormat::PandocNative,
            ] {
                let mut out = Vec::new();
                let source = FakeSource::new(events.clone(), None);
                let result = run_conversion(source, AnyWriter::new(format, &mut out));
                assert_eq!(
                    internal(result.unwrap_err()),
                    expected,
                    "{format:?} with {events:?}"
                );
            }
        }
    }
}

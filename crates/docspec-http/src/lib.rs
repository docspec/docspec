#![forbid(unsafe_code)]
//! HTTP API server for `DocSpec` document conversion.

extern crate alloc;

pub mod cache;
mod discovery;
pub mod error;
pub mod format;
pub mod handlers;
pub mod metrics;
pub mod mime;
pub mod mime_parser;
mod openapi;
pub mod router;
pub mod server;
pub mod telemetry;
pub mod tracing_init;

pub use openapi::json as openapi_json;
pub use server::{serve, ServerConfig, ServerError};

/// Initialize Sentry (if DSN env var set) and return a guard that flushes Sentry on drop.
/// MUST be called BEFORE building the tokio runtime; `main()` MUST hold the returned guard for the entire process lifetime.
#[must_use = "dropping the guard flushes and shuts down Sentry; bind it to a named variable for the life of the process"]
#[inline]
pub fn init_telemetry() -> telemetry::TelemetryGuard {
    telemetry::init()
}

/// Initialize the global tracing subscriber. Called internally by [`run_server`].
///
/// Idempotent: if a global subscriber is already installed, this is a no-op so library
/// consumers can safely call [`run_server`] more than once per process.
#[inline]
pub fn init_tracing() {
    // Discard the "already initialized" error — the global subscriber is a process-wide
    // singleton, so subsequent calls are correctly handled as no-ops.
    drop(tracing_init::try_init());
}

/// Synchronous server entrypoint. Builds a multi-threaded tokio runtime, installs the
/// global tracing subscriber, and runs the HTTP server until SIGINT/SIGTERM.
///
/// # Lifetime requirement
///
/// The caller MUST call [`init_telemetry`] BEFORE this function and hold the returned
/// `TelemetryGuard` for the entire process lifetime.
///
/// # Errors
///
/// Returns [`ServerError`] if runtime construction fails or the HTTP server fails.
#[inline]
pub fn run_server(config: ServerConfig) -> Result<(), ServerError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(ServerError::RuntimeBuild)?;

    runtime.block_on(async {
        init_tracing();
        serve(config).await
    })
}

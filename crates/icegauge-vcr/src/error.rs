//! Error types for `icegauge-vcr`.

use thiserror::Error;

/// Errors produced by cassette loading, scrubbing, recording, or replaying.
#[derive(Debug, Error)]
pub enum VcrError {
    /// Failed to read or write a cassette file.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Failed to parse or serialize cassette JSON.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Invalid upstream or listen URL/address.
    #[error("URL/address error: {0}")]
    InvalidAddress(String),

    /// HTTP client/upstream forwarding error.
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    /// Secret leakage check failed before persisting a cassette.
    #[error("secret scrubbing invariant violated: {0:?}")]
    SecretLeak(Vec<String>),
}

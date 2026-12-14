//! Error types for `icegauge-engines`.

use icegauge_spec::SpecError;
use thiserror::Error;

/// Errors raised while configuring or executing engine conformance drivers.
#[derive(Debug, Error)]
pub enum EngineError {
    /// Spec/profile configuration error.
    #[error(transparent)]
    Spec(#[from] SpecError),

    /// Invalid catalog URI.
    #[error("invalid catalog URI `{0}`: {1}")]
    InvalidCatalogUri(String, #[source] url::ParseError),

    /// Subprocess execution or JSON IPC error.
    #[error("subprocess driver error: {0}")]
    Subprocess(String),

    /// Native Iceberg catalog error.
    #[error("iceberg error: {0}")]
    Iceberg(#[from] iceberg::Error),
}

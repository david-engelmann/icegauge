//! Error types for `icegauge-spec`.

use thiserror::Error;

/// Errors returned when loading catalog profiles, resolving configuration,
/// or serializing conformance reports.
#[derive(Debug, Error)]
pub enum SpecError {
    /// Failed to read or write a file on disk.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Failed to parse a TOML catalog profile.
    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    /// Failed to serialize or deserialize a JSON report.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Referenced environment variable in `catalog_uri` was not set.
    #[error("missing environment variable `{0}` referenced in catalog_uri")]
    MissingEnvVar(String),

    /// Requested an unknown engine identifier.
    #[error("unknown engine `{0}` (expected one of: iceberg-rust, datafusion, duckdb, pyiceberg)")]
    InvalidEngine(String),
}

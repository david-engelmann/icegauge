//! Engine drivers for `iceberg-rust`, Apache DataFusion, DuckDB, and PyIceberg.

pub mod common;
pub mod datafusion;
pub mod error;
pub mod iceberg_rust;
pub mod rest_probe;
pub mod subprocess;

use async_trait::async_trait;
use chrono::Utc;
use datafusion::DataFusionDriver;
pub use error::EngineError;
use iceberg_rust::IcebergRustDriver;
use icegauge_spec::{
    checks_for_profile, summarize_engines, CatalogProfile, CheckOutcome, CheckSpec, CheckSuite,
    ConformanceReport, SpecError,
};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use subprocess::{DuckDbDriver, PyIcebergDriver};

/// Supported conformance target engines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EngineKind {
    IcebergRust,
    DataFusion,
    DuckDb,
    PyIceberg,
}

impl EngineKind {
    /// Canonical CLI slug for this engine.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::IcebergRust => "iceberg-rust",
            Self::DataFusion => "datafusion",
            Self::DuckDb => "duckdb",
            Self::PyIceberg => "pyiceberg",
        }
    }

    /// Parses a comma-separated list of engine names (e.g. `"iceberg-rust,datafusion"`).
    pub fn parse_csv(csv: &str) -> Result<Vec<Self>, SpecError> {
        let mut engines = Vec::new();
        for token in csv.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let parsed = EngineKind::from_str(token)?;
            if !engines.contains(&parsed) {
                engines.push(parsed);
            }
        }
        if engines.is_empty() {
            return Err(SpecError::InvalidEngine(csv.to_string()));
        }
        Ok(engines)
    }
}

impl fmt::Display for EngineKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EngineKind {
    type Err = SpecError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "iceberg-rust" | "iceberg_rust" | "rust" => Ok(Self::IcebergRust),
            "datafusion" => Ok(Self::DataFusion),
            "duckdb" => Ok(Self::DuckDb),
            "pyiceberg" => Ok(Self::PyIceberg),
            other => Err(SpecError::InvalidEngine(other.to_string())),
        }
    }
}

/// Capability and version reported by an engine driver before running checks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineAvailability {
    pub engine: String,
    pub version: String,
    pub available: bool,
    pub reason: Option<String>,
}

/// Runtime parameters controlling a conformance suite execution.
#[derive(Debug, Clone)]
pub struct EngineRunConfig {
    pub iterations: usize,
    pub suite_filter: Option<CheckSuite>,
    pub check_filter: Option<Vec<String>>,
}

impl Default for EngineRunConfig {
    fn default() -> Self {
        Self {
            iterations: 3,
            suite_filter: None,
            check_filter: None,
        }
    }
}

/// Trait implemented by every native or subprocess engine driver.
#[async_trait]
pub trait EngineDriver: Send + Sync {
    /// Engine slug (e.g. `"iceberg-rust"`).
    fn id(&self) -> &'static str;

    /// Probes whether the engine runtime/binaries are available locally.
    async fn probe(&self) -> EngineAvailability;

    /// Executes `checks` against `catalog_uri` using `profile`.
    async fn run_checks(
        &self,
        profile: &CatalogProfile,
        catalog_uri: &str,
        checks: &[CheckSpec],
        config: &EngineRunConfig,
    ) -> Vec<CheckOutcome>;
}

/// Instantiates the concrete driver for an [`EngineKind`].
pub fn driver_for(kind: EngineKind) -> Box<dyn EngineDriver> {
    match kind {
        EngineKind::IcebergRust => Box::new(IcebergRustDriver),
        EngineKind::DataFusion => Box::new(DataFusionDriver),
        EngineKind::DuckDb => Box::new(DuckDbDriver),
        EngineKind::PyIceberg => Box::new(PyIcebergDriver),
    }
}

/// Executes the conformance suite across `engines` against `profile` and produces a [`ConformanceReport`].
pub async fn run_suite(
    profile: &CatalogProfile,
    engines: &[EngineKind],
    config: &EngineRunConfig,
) -> Result<ConformanceReport, EngineError> {
    let catalog_uri = profile.resolved_catalog_uri()?;
    url::Url::parse(&catalog_uri)
        .map_err(|e| EngineError::InvalidCatalogUri(catalog_uri.clone(), e))?;

    let mut checks = checks_for_profile(profile);
    if let Some(suite) = config.suite_filter {
        checks.retain(|c| c.suite == suite);
    }
    if let Some(ref ids) = config.check_filter {
        if !ids.is_empty() {
            checks.retain(|c| ids.iter().any(|id| id == c.id));
        }
    }
    let mut engine_meta = Vec::with_capacity(engines.len());
    let mut outcomes = Vec::new();

    for &kind in engines {
        let driver = driver_for(kind);
        let avail = driver.probe().await;
        tracing::info!(
            engine = avail.engine,
            version = avail.version,
            available = avail.available,
            "probed conformance engine"
        );
        engine_meta.push((avail.engine.clone(), avail.version.clone(), avail.available));
        let mut engine_outcomes = driver
            .run_checks(profile, &catalog_uri, &checks, config)
            .await;
        outcomes.append(&mut engine_outcomes);
    }

    let summary = summarize_engines(&engine_meta, &outcomes);

    Ok(icegauge_spec::scrub::scrub_report(&ConformanceReport {
        schema_version: "1.0".to_string(),
        generated_at: Utc::now().to_rfc3339(),
        profile_name: profile.name.clone(),
        catalog_uri,
        warehouse: profile.warehouse.clone(),
        namespace: profile.namespace.clone(),
        engines: summary,
        outcomes,
    }))
}

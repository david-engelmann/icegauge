//! Catalog profile definitions and `${ENV_VAR}` resolution.

use crate::error::SpecError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

/// Target Iceberg REST catalog configuration and enabled conformance suites.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogProfile {
    pub name: String,
    pub catalog_uri: String,
    pub warehouse: String,
    pub namespace: String,
    pub auth_mode: String,
    pub vended_credentials: bool,
    pub enable_v3_checks: bool,
    pub enable_view_checks: bool,
    pub enable_abac_checks: bool,
    #[serde(default)]
    pub prefix: Option<String>,
}

impl CatalogProfile {
    /// Loads and parses a TOML [`CatalogProfile`] from disk.
    pub fn from_file(path: &Path) -> Result<Self, SpecError> {
        let raw = std::fs::read_to_string(path)?;
        let profile = toml::from_str(&raw)?;
        Ok(profile)
    }

    /// Expands `${ENV_VAR}` placeholders in `catalog_uri` from the process environment.
    pub fn resolved_catalog_uri(&self) -> Result<String, SpecError> {
        static ENV_RE: OnceLock<Regex> = OnceLock::new();
        let re = ENV_RE.get_or_init(|| {
            Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}").expect("valid env var regex")
        });

        let mut out = String::with_capacity(self.catalog_uri.len());
        let mut last = 0;
        for caps in re.captures_iter(&self.catalog_uri) {
            let full = caps.get(0).expect("full match");
            let var_name = caps.get(1).expect("capture group").as_str();
            out.push_str(&self.catalog_uri[last..full.start()]);
            let val = std::env::var(var_name)
                .map_err(|_| SpecError::MissingEnvVar(var_name.to_string()))?;
            out.push_str(&val);
            last = full.end();
        }
        out.push_str(&self.catalog_uri[last..]);
        Ok(out)
    }

    /// Returns a cloned profile with `catalog_uri` overridden (e.g. to point at a local VCR server).
    pub fn with_catalog_uri(&self, uri: impl Into<String>) -> Self {
        let mut cloned = self.clone();
        cloned.catalog_uri = uri.into();
        cloned
    }

    /// Returns the catalog prefix, falling back to `warehouse` when unset.
    pub fn effective_prefix(&self) -> &str {
        self.prefix.as_deref().unwrap_or(&self.warehouse)
    }
}

//! Shared schemas, auth configuration, error formatting, and outcome builders
//! for native Rust engine drivers.

use iceberg::spec::{NestedField, PrimitiveType, Schema, Transform, Type, UnboundPartitionSpec};
use icegauge_spec::{
    percentile_ms, scrub::scrub_outcome, CatalogProfile, CheckEvidence, CheckOutcome, CheckStatus,
    CheckSuite,
};
use serde_json::Value;
use std::collections::HashMap;

/// Canonical Iceberg v2 test schema used for `orders_v2_tck` table creation checks.
///
/// Note: omits `identifier-field-ids` because Databricks Unity Catalog Iceberg REST
/// rejects identifier columns on REST `POST /tables` (ErrorCode 2014).
pub fn orders_v2_schema() -> Schema {
    Schema::builder()
        .with_schema_id(0)
        .with_fields(vec![
            NestedField::required(1, "order_id", Type::Primitive(PrimitiveType::Long)).into(),
            NestedField::optional(2, "status", Type::Primitive(PrimitiveType::String)).into(),
            NestedField::optional(3, "total_cents", Type::Primitive(PrimitiveType::Long)).into(),
            NestedField::optional(4, "updated_at", Type::Primitive(PrimitiveType::Timestamptz))
                .into(),
        ])
        .build()
        .expect("valid v2 schema")
}

/// Canonical Iceberg v3 schema used for `clustered_v3` partition-to-liquid-clustering checks.
pub fn clustered_v3_schema() -> Schema {
    Schema::builder()
        .with_schema_id(0)
        .with_fields(vec![
            NestedField::required(1, "id", Type::Primitive(PrimitiveType::Long)).into(),
            NestedField::optional(2, "region", Type::Primitive(PrimitiveType::String)).into(),
            NestedField::optional(3, "event_date", Type::Primitive(PrimitiveType::Date)).into(),
        ])
        .build()
        .expect("valid clustered_v3 schema")
}

/// Canonical partition spec submitted when testing UC partition-to-liquid-clustering translation.
pub fn clustered_v3_partition_spec() -> UnboundPartitionSpec {
    UnboundPartitionSpec::builder()
        .with_spec_id(0)
        .add_partition_field(2, "region", Transform::Identity)
        .expect("partition field")
        .add_partition_field(3, "event_date", Transform::Identity)
        .expect("partition field")
        .build()
}

/// Resolves an optional Bearer token from `ICEGAUGE_TOKEN` or `DATABRICKS_TOKEN`
/// when `profile.auth_mode != "none"`.
pub fn bearer_token_from_env(profile: &CatalogProfile) -> Option<String> {
    if profile.auth_mode.eq_ignore_ascii_case("none") {
        return std::env::var("ICEGAUGE_TOKEN")
            .ok()
            .filter(|s| !s.is_empty());
    }
    std::env::var("ICEGAUGE_TOKEN")
        .or_else(|_| std::env::var("DATABRICKS_TOKEN"))
        .ok()
        .filter(|s| !s.is_empty())
}

/// Populates `RestCatalogBuilder` authentication properties from environment variables
/// and sets `rest.auth.type` explicitly.
pub fn auth_props_from_env(profile: &CatalogProfile) -> HashMap<String, String> {
    let mut props = HashMap::new();
    if let Some(tok) = bearer_token_from_env(profile) {
        props.insert("rest.auth.type".to_string(), "oauth2".to_string());
        props.insert("token".to_string(), tok);
    } else if !profile.auth_mode.eq_ignore_ascii_case("none") {
        if let (Ok(cid), Ok(csec)) = (
            std::env::var("DATABRICKS_CLIENT_ID"),
            std::env::var("DATABRICKS_CLIENT_SECRET"),
        ) {
            if !cid.is_empty() && !csec.is_empty() {
                props.insert("rest.auth.type".to_string(), "oauth2".to_string());
                props.insert("credential".to_string(), format!("{cid}:{csec}"));
                if let Ok(token_uri) = std::env::var("DATABRICKS_OAUTH_TOKEN_URI") {
                    if !token_uri.is_empty() {
                        props.insert("oauth2-server-uri".to_string(), token_uri);
                    }
                }
            }
        }
    }
    props
        .entry("rest.auth.type".to_string())
        .or_insert_with(|| "none".to_string());
    props
}

/// Extracts a concise single-line diagnostic from an [`iceberg::Error`] without
/// embedding volatile raw HTTP response header maps.
pub fn concise_iceberg_error(err: &iceberg::Error) -> String {
    format!("{:?}: {}", err.kind(), err.message())
}

/// Fluent builder for [`CheckOutcome`], keeping call sites clean and consistent.
#[derive(Debug, Clone)]
pub struct OutcomeBuilder {
    check_id: String,
    suite: CheckSuite,
    engine: String,
    engine_version: String,
    status: CheckStatus,
    p50_ms: f64,
    p95_ms: f64,
    http_status: Option<u16>,
    error_model: Option<Value>,
    stderr_excerpt: Option<String>,
    notes: Option<String>,
    evidence: Option<CheckEvidence>,
}

impl OutcomeBuilder {
    /// Starts a new [`OutcomeBuilder`].
    pub fn new(
        check_id: impl Into<String>,
        suite: CheckSuite,
        engine: impl Into<String>,
        engine_version: impl Into<String>,
        status: CheckStatus,
    ) -> Self {
        Self {
            check_id: check_id.into(),
            suite,
            engine: engine.into(),
            engine_version: engine_version.into(),
            status,
            p50_ms: 0.0,
            p95_ms: 0.0,
            http_status: None,
            error_model: None,
            stderr_excerpt: None,
            notes: None,
            evidence: None,
        }
    }

    /// Computes p50 and p95 latencies from raw millisecond samples.
    pub fn samples(mut self, samples: &[f64]) -> Self {
        self.p50_ms = percentile_ms(samples, 50.0);
        self.p95_ms = percentile_ms(samples, 95.0);
        self
    }

    /// Attaches the observed HTTP status code.
    pub fn http_status(mut self, status: Option<u16>) -> Self {
        self.http_status = status;
        self
    }

    /// Attaches the Iceberg REST `ErrorModel` JSON payload.
    pub fn error_model(mut self, error_model: Option<Value>) -> Self {
        self.error_model = error_model;
        self
    }

    /// Attaches a concise stderr/diagnostic excerpt.
    pub fn stderr(mut self, excerpt: Option<String>) -> Self {
        self.stderr_excerpt = excerpt;
        self
    }

    /// Attaches human-readable notes.
    pub fn notes(mut self, notes: Option<String>) -> Self {
        self.notes = notes;
        self
    }

    /// Attaches scrubbed request/response evidence.
    pub fn evidence(mut self, evidence: Option<CheckEvidence>) -> Self {
        self.evidence = evidence;
        self
    }

    /// Builds and scrubs the final [`CheckOutcome`].
    pub fn build(self) -> CheckOutcome {
        scrub_outcome(&CheckOutcome {
            check_id: self.check_id,
            suite: self.suite,
            engine: self.engine,
            engine_version: self.engine_version,
            status: self.status,
            p50_ms: self.p50_ms,
            p95_ms: self.p95_ms,
            http_status: self.http_status,
            error_model: self.error_model,
            stderr_excerpt: self.stderr_excerpt,
            notes: self.notes,
            evidence: self.evidence,
        })
    }
}

/// Result of inspecting an Iceberg REST `LoadTableResult` or `/credentials` payload.
#[derive(Debug, Clone, Default)]
pub struct VendedCredSummary {
    pub via_storage_credentials: bool,
    pub via_config_keys: bool,
    pub matched_keys: Vec<String>,
    pub region_or_endpoint: Option<String>,
    pub storage_scheme: Option<String>,
}

impl VendedCredSummary {
    pub fn has_credentials(&self) -> bool {
        self.via_storage_credentials || self.via_config_keys
    }
}

/// Inspects a `LoadTableResult` or `/credentials` JSON payload for either non-empty
/// `storage-credentials` entries or credential keys embedded directly inside `config`.
pub fn inspect_credential_vending(body: &Value) -> VendedCredSummary {
    let mut summary = VendedCredSummary::default();

    if let Some(loc) = body
        .pointer("/metadata/location")
        .or_else(|| body.get("metadata-location"))
        .and_then(Value::as_str)
    {
        if let Some((scheme, _)) = loc.split_once("://") {
            summary.storage_scheme = Some(scheme.to_ascii_lowercase());
        }
    }

    if let Some(arr) = body.get("storage-credentials").and_then(Value::as_array) {
        if !arr.is_empty() {
            summary.via_storage_credentials = true;
            summary.matched_keys.push("storage-credentials".to_string());
        }
    }

    if let Some(cfg) = body.get("config").and_then(Value::as_object) {
        const CRED_KEYS: &[&str] = &[
            "s3.access-key-id",
            "s3.secret-access-key",
            "s3.session-token",
            "r2.access-key-id",
            "r2.secret-access-key",
            "r2.session-token",
            "adls.sas-token",
            "gcs.oauth2.token",
        ];
        for key in CRED_KEYS {
            if cfg
                .get(*key)
                .and_then(Value::as_str)
                .is_some_and(|v| !v.is_empty())
            {
                summary.via_config_keys = true;
                summary.matched_keys.push((*key).to_string());
            }
        }
        for (k, v) in cfg {
            if (k.starts_with("adls.sas-token.") || k.ends_with(".sas-token"))
                && v.as_str().is_some_and(|s| !s.is_empty())
            {
                summary.via_config_keys = true;
                summary.matched_keys.push(k.clone());
            }
        }
        let region = cfg.get("client.region").and_then(Value::as_str);
        let endpoint = cfg.get("s3.endpoint").and_then(Value::as_str);
        summary.region_or_endpoint = match (endpoint, region) {
            (Some(ep), Some(r)) => Some(format!("endpoint={ep}, region={r}")),
            (Some(ep), None) => Some(format!("endpoint={ep}")),
            (None, Some(r)) => Some(format!("region={r}")),
            (None, None) => None,
        };
    }

    summary
}

/// Builds a compact [`CheckEvidence`] record from a request line and optional response excerpt.
pub fn make_evidence(
    request: impl Into<String>,
    response_excerpt: Option<String>,
) -> CheckEvidence {
    CheckEvidence {
        request: request.into(),
        response_excerpt,
        cassette_hint: None,
    }
}

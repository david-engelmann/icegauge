//! Lightweight REST HTTP probe helpers for capturing exact HTTP status codes
//! and Iceberg REST `ErrorModel` JSON payloads alongside native engine calls.

use serde_json::Value;
use std::time::{Duration, Instant};

/// Raw HTTP probe outcome preserving exact status code and `ErrorModel` payload.
#[derive(Debug, Clone)]
pub struct ProbeHttpResult {
    pub status: Option<u16>,
    pub body: Option<Value>,
    pub error_model: Option<Value>,
    pub transport_error: Option<String>,
    pub latency_ms: f64,
}

impl ProbeHttpResult {
    /// Returns true if HTTP response was 2xx.
    pub fn is_success(&self) -> bool {
        self.status.is_some_and(|s| (200..300).contains(&s))
    }

    /// Formats a concise diagnostic excerpt on HTTP or transport failure.
    pub fn failure_excerpt(&self) -> Option<String> {
        if let Some(err) = &self.transport_error {
            return Some(err.clone());
        }
        if let Some(em) = &self.error_model {
            let msg = em
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("Iceberg REST ErrorModel");
            let ty = em
                .get("error")
                .and_then(|e| e.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("Error");
            return Some(format!("HTTP {} {ty}: {msg}", self.status.unwrap_or(0)));
        }
        self.status
            .filter(|s| *s >= 400)
            .map(|s| format!("HTTP {s}"))
    }
}

/// Shared `reqwest` client anchored to a catalog base URI.
#[derive(Debug, Clone)]
pub struct RestProbe {
    client: reqwest::Client,
    base_uri: String,
    bearer_token: Option<String>,
}

impl RestProbe {
    /// Builds a new [`RestProbe`] for `base_uri`.
    pub fn new(base_uri: impl Into<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("reqwest client build");
        Self {
            client,
            base_uri: base_uri.into().trim_end_matches('/').to_string(),
            bearer_token: None,
        }
    }

    /// Attaches an optional Bearer token for authenticated live probes.
    pub fn with_bearer_token(mut self, token: Option<String>) -> Self {
        self.bearer_token = token;
        self
    }

    /// Fetches `GET /v1/config?warehouse=<warehouse>` and returns the server-advertised
    /// `overrides.prefix` (or `defaults.prefix`), falling back to `fallback`.
    pub async fn discover_prefix(&self, warehouse: &str, fallback: &str) -> String {
        let res = self
            .get_json(&format!("/v1/config?warehouse={warehouse}"), &[])
            .await;
        if let Some(body) = res.body {
            if let Some(p) = body
                .pointer("/overrides/prefix")
                .or_else(|| body.pointer("/defaults/prefix"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                return p.to_string();
            }
        }
        fallback.to_string()
    }

    /// Sends a GET request to `rel_path` (e.g. `"/v1/config"`).
    pub async fn get_json(&self, rel_path: &str, headers: &[(&str, &str)]) -> ProbeHttpResult {
        let url = format!("{}{}", self.base_uri, rel_path);
        let mut req = self.client.get(&url);
        if let Some(tok) = &self.bearer_token {
            req = req.bearer_auth(tok);
        }
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        execute_probe(req).await
    }

    /// Sends a POST JSON request to `rel_path`.
    pub async fn post_json(
        &self,
        rel_path: &str,
        payload: &Value,
        headers: &[(&str, &str)],
    ) -> ProbeHttpResult {
        let url = format!("{}{}", self.base_uri, rel_path);
        let mut req = self.client.post(&url).json(payload);
        if let Some(tok) = &self.bearer_token {
            req = req.bearer_auth(tok);
        }
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        execute_probe(req).await
    }

    /// Sends a POST `application/x-www-form-urlencoded` request to `rel_path`.
    pub async fn post_form(&self, rel_path: &str, form: &[(&str, &str)]) -> ProbeHttpResult {
        let url = format!("{}{}", self.base_uri, rel_path);
        let mut req = self.client.post(&url).form(form);
        if let Some(tok) = &self.bearer_token {
            req = req.bearer_auth(tok);
        }
        execute_probe(req).await
    }
}

async fn execute_probe(req: reqwest::RequestBuilder) -> ProbeHttpResult {
    let start = Instant::now();
    match req.send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let text = resp.text().await.unwrap_or_default();
            let latency_ms = start.elapsed().as_secs_f64() * 1000.0;
            let body = serde_json::from_str::<Value>(&text).ok();
            let error_model = extract_error_model(status, body.as_ref(), &text);
            ProbeHttpResult {
                status: Some(status),
                body,
                error_model,
                transport_error: None,
                latency_ms,
            }
        }
        Err(err) => ProbeHttpResult {
            status: None,
            body: None,
            error_model: None,
            transport_error: Some(err.to_string()),
            latency_ms: start.elapsed().as_secs_f64() * 1000.0,
        },
    }
}

/// Extracts an Iceberg REST `ErrorModel` JSON payload when HTTP status >= 400 or `"error"` is present.
pub fn extract_error_model(status: u16, body: Option<&Value>, raw_text: &str) -> Option<Value> {
    if let Some(val) = body {
        if val.get("error").is_some() {
            return Some(val.clone());
        }
        if status >= 400 {
            return Some(serde_json::json!({
                "error": {
                    "message": val.to_string(),
                    "type": "HttpError",
                    "code": status
                }
            }));
        }
        return None;
    }

    if status >= 400 {
        let excerpt: String = raw_text.chars().take(240).collect();
        return Some(serde_json::json!({
            "error": {
                "message": excerpt,
                "type": "HttpError",
                "code": status
            }
        }));
    }
    None
}

/// Shared OAuth2 token endpoint check across drivers.
pub async fn probe_oauth_token(
    engine: &str,
    engine_version: &str,
    probe: &RestProbe,
    iterations: usize,
) -> icegauge_spec::CheckOutcome {
    let mut samples = Vec::with_capacity(iterations);
    let mut last = None;
    for _ in 0..iterations {
        let res = probe
            .post_form(
                "/v1/oauth/tokens",
                &[("grant_type", "client_credentials"), ("scope", "catalog")],
            )
            .await;
        samples.push(res.latency_ms);
        last = Some(res);
    }
    let last = last.expect("at least one iteration executed");
    let has_token = last
        .body
        .as_ref()
        .and_then(|b| b.get("access_token"))
        .is_some();
    let (status, stderr_excerpt, notes) = if last.is_success() && has_token {
        (
            icegauge_spec::CheckStatus::Pass,
            None,
            Some("OAuth2 token endpoint returned Bearer access_token".to_string()),
        )
    } else if matches!(last.status, Some(404 | 405 | 501)) {
        (
            icegauge_spec::CheckStatus::Unsupported,
            Some(format!(
                "Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP {}; Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — see https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)",
                last.status.unwrap_or(404)
            )),
            Some("Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported".to_string()),
        )
    } else {
        (
            icegauge_spec::CheckStatus::Fail,
            last.failure_excerpt(),
            None,
        )
    };
    let excerpt = notes.clone().or_else(|| stderr_excerpt.clone());
    icegauge_spec::scrub::scrub_outcome(&icegauge_spec::CheckOutcome {
        check_id: "disc.oauth_token".to_string(),
        suite: icegauge_spec::CheckSuite::Discovery,
        engine: engine.to_string(),
        engine_version: engine_version.to_string(),
        status,
        p50_ms: icegauge_spec::percentile_ms(&samples, 50.0),
        p95_ms: icegauge_spec::percentile_ms(&samples, 95.0),
        http_status: last.status,
        error_model: last.error_model,
        stderr_excerpt,
        notes,
        evidence: Some(crate::common::make_evidence(
            "POST /v1/oauth/tokens",
            excerpt,
        )),
    })
}

/// Shared optimistic concurrency 409 CommitFailedException probe across drivers.
pub async fn probe_optimistic_conflict(
    engine: &str,
    engine_version: &str,
    probe: &RestProbe,
    profile: &icegauge_spec::CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> icegauge_spec::CheckOutcome {
    let path = format!(
        "/v1/{prefix}/namespaces/{}/tables/orders_v2",
        profile.namespace
    );
    let payload = serde_json::json!({
        "requirements": [
            {
                "type": "assert-ref-snapshot-id",
                "ref": "main",
                "snapshot-id": 999999
            }
        ],
        "updates": [
            {
                "action": "set-properties",
                "updates": {
                    "icegauge.conflict_probe": "true"
                }
            }
        ]
    });

    let mut samples = Vec::with_capacity(iterations);
    let mut last = None;
    for _ in 0..iterations {
        let res = probe.post_json(&path, &payload, &[]).await;
        samples.push(res.latency_ms);
        last = Some(res);
    }

    let last = last.expect("at least one iteration executed");
    let (status, stderr_excerpt, notes) = if last.status == Some(409) {
        (
            icegauge_spec::CheckStatus::Pass,
            None,
            Some(
                "catalog enforced optimistic concurrency and surfaced 409 CommitFailedException"
                    .to_string(),
            ),
        )
    } else {
        (
            icegauge_spec::CheckStatus::Fail,
            last.failure_excerpt()
                .or_else(|| Some(format!("expected HTTP 409, got {:?}", last.status))),
            None,
        )
    };

    let excerpt = notes.clone().or_else(|| stderr_excerpt.clone());
    icegauge_spec::scrub::scrub_outcome(&icegauge_spec::CheckOutcome {
        check_id: "conc.optimistic_conflict".to_string(),
        suite: icegauge_spec::CheckSuite::ConcurrencyAndAbac,
        engine: engine.to_string(),
        engine_version: engine_version.to_string(),
        status,
        p50_ms: icegauge_spec::percentile_ms(&samples, 50.0),
        p95_ms: icegauge_spec::percentile_ms(&samples, 95.0),
        http_status: last.status,
        error_model: last.error_model,
        stderr_excerpt,
        notes,
        evidence: Some(crate::common::make_evidence(
            format!("POST {path}"),
            excerpt,
        )),
    })
}

/// Shared External UC Views list & load REST probe for engines lacking ViewCatalog.
pub async fn probe_views_unsupported(
    engine: &str,
    engine_version: &str,
    probe: &RestProbe,
    profile: &icegauge_spec::CatalogProfile,
    prefix: &str,
    iterations: usize,
    reason: &str,
) -> icegauge_spec::CheckOutcome {
    let mut samples = Vec::with_capacity(iterations);
    let mut last_list = None;
    let mut last_load = None;
    for _ in 0..iterations {
        let list_res = probe
            .get_json(
                &format!("/v1/{prefix}/namespaces/{}/views", profile.namespace),
                &[],
            )
            .await;
        let load_res = probe
            .get_json(
                &format!(
                    "/v1/{prefix}/namespaces/{}/views/active_orders_view",
                    profile.namespace
                ),
                &[],
            )
            .await;
        samples.push(list_res.latency_ms + load_res.latency_ms);
        last_list = Some(list_res);
        last_load = Some(load_res);
    }
    let list_res = last_list.expect("at least one iteration executed");
    let load_res = last_load.expect("at least one iteration executed");
    let http_status = load_res.status.or(list_res.status);
    let error_model = load_res.error_model.or(list_res.error_model);

    let view_path = format!(
        "/v1/{prefix}/namespaces/{}/views/active_orders_view",
        profile.namespace
    );
    let diag = format!(
        "{reason} (raw REST endpoint returned HTTP {}; upstream: https://github.com/apache/iceberg-rust/issues/490)",
        http_status.unwrap_or(0)
    );
    icegauge_spec::scrub::scrub_outcome(&icegauge_spec::CheckOutcome {
        check_id: "views.list_and_load".to_string(),
        suite: icegauge_spec::CheckSuite::ViewsAndCredentials,
        engine: engine.to_string(),
        engine_version: engine_version.to_string(),
        status: icegauge_spec::CheckStatus::Unsupported,
        p50_ms: icegauge_spec::percentile_ms(&samples, 50.0),
        p95_ms: icegauge_spec::percentile_ms(&samples, 95.0),
        http_status,
        error_model,
        stderr_excerpt: Some(diag.clone()),
        notes: Some(
            "Catalog advertises External UC Views, but driver lacks ViewCatalog API (apache/iceberg-rust#490)"
                .to_string(),
        ),
        evidence: Some(crate::common::make_evidence(
            format!("GET {view_path}"),
            Some(diag),
        )),
    })
}

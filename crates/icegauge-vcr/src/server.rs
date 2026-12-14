//! Axum-based deterministic offline replay server and transparent recording proxy.

use crate::cassette::{
    normalize_rest_path, write_cassette_entry, CassetteEntry, CassetteStore, ReplayRequest,
};
use crate::error::VcrError;
use crate::scrub::{scrub_headers, scrub_query, scrub_text};
use axum::body::{to_bytes, Body};
use axum::extract::State;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Request, Response, StatusCode, Uri};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use url::Url;

const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

/// Running offline replay server handle.
pub struct ReplayServerHandle {
    addr: SocketAddr,
    shutdown_tx: Option<oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<()>>,
    cassette_count: usize,
    state: ReplayState,
}

impl ReplayServerHandle {
    /// Bound local socket address (e.g. `127.0.0.1:8181`).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// HTTP base URL (`http://127.0.0.1:<port>`).
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Number of loaded cassettes.
    pub fn cassette_count(&self) -> usize {
        self.cassette_count
    }

    /// Returns a scrubbed JSON summary of cassette hit counts, unhit cassette IDs, and misses.
    pub fn coverage_snapshot(&self) -> Value {
        self.state.coverage_snapshot()
    }

    /// Gracefully shuts down the replay server.
    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}

impl Drop for ReplayServerHandle {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

#[derive(Clone)]
struct ReplayState {
    store: Arc<CassetteStore>,
    hits: Arc<Mutex<BTreeMap<String, usize>>>,
    unmatched: Arc<Mutex<Vec<String>>>,
}

impl ReplayState {
    fn coverage_snapshot(&self) -> Value {
        let hits = self.hits.lock().map(|g| g.clone()).unwrap_or_default();
        let unmatched = self.unmatched.lock().map(|g| g.clone()).unwrap_or_default();
        let total_cassettes = self.store.len();
        let hit_cassettes = self
            .store
            .entries()
            .iter()
            .filter(|e| hits.get(&e.id).copied().unwrap_or(0) > 0)
            .count();
        let unhit_ids: Vec<String> = self
            .store
            .entries()
            .iter()
            .filter(|e| hits.get(&e.id).copied().unwrap_or(0) == 0)
            .map(|e| e.id.clone())
            .collect();
        json!({
            "total_cassettes": total_cassettes,
            "hit_cassettes": hit_cassettes,
            "missed_cassettes": total_cassettes.saturating_sub(hit_cassettes),
            "hit_counts": hits,
            "unhit_ids": unhit_ids,
            "unmatched_requests": unmatched,
        })
    }
}

/// Starts a deterministic offline Iceberg REST replay server backed by `cassettes_dir`.
pub async fn start_replay_server(
    cassettes_dir: &Path,
    listen_addr: &str,
) -> Result<ReplayServerHandle, VcrError> {
    let store = Arc::new(CassetteStore::load_dir(cassettes_dir)?);
    let cassette_count = store.len();
    let state = ReplayState {
        store,
        hits: Arc::new(Mutex::new(BTreeMap::new())),
        unmatched: Arc::new(Mutex::new(Vec::new())),
    };

    let app = Router::new()
        .route("/health", get(health_handler))
        .route("/_icegauge/health", get(health_handler))
        .route("/_icegauge/coverage", get(coverage_handler))
        .fallback(replay_fallback)
        .with_state(state.clone());

    let listener = TcpListener::bind(listen_addr).await?;
    let addr = listener.local_addr()?;
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let task = tokio::spawn(async move {
        let server = axum::serve(listener, app).with_graceful_shutdown(async {
            let _ = shutdown_rx.await;
        });
        if let Err(err) = server.await {
            tracing::error!("replay server error: {err}");
        }
    });

    Ok(ReplayServerHandle {
        addr,
        shutdown_tx: Some(shutdown_tx),
        task: Some(task),
        cassette_count,
        state,
    })
}

async fn health_handler(State(state): State<ReplayState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "cassettes": state.store.len(),
    }))
}

async fn coverage_handler(State(state): State<ReplayState>) -> Json<Value> {
    Json(state.coverage_snapshot())
}

async fn replay_fallback(State(state): State<ReplayState>, req: Request<Body>) -> Response<Body> {
    let method = req.method().as_str().to_string();
    let uri = req.uri().clone();
    let path = uri.path().to_string();
    let query = parse_query(&uri);
    let headers = headers_to_map(req.headers());
    let body_bytes = to_bytes(req.into_body(), MAX_BODY_BYTES)
        .await
        .unwrap_or_default();
    let body_text = String::from_utf8_lossy(&body_bytes);

    let replay_req = ReplayRequest {
        method: &method,
        path: &path,
        query: &query,
        headers: &headers,
        body_text: &body_text,
    };

    if let Some(entry) = state.store.find_match(&replay_req) {
        if let Ok(mut hits) = state.hits.lock() {
            *hits.entry(entry.id.clone()).or_insert(0) += 1;
        }
        let status = StatusCode::from_u16(entry.status).unwrap_or(StatusCode::OK);
        let mut resp_headers = HeaderMap::new();
        for (k, v) in &entry.response_headers {
            let lower = k.to_ascii_lowercase();
            if lower == "content-length" || lower == "transfer-encoding" || lower == "connection" {
                continue;
            }
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                resp_headers.insert(name, val);
            }
        }
        if !resp_headers.contains_key("content-type") {
            resp_headers.insert(
                HeaderName::from_static("content-type"),
                HeaderValue::from_static("application/json"),
            );
        }

        let aligned_body =
            align_asserted_table_uuid(&method, status, &body_text, &entry.response_body);
        let body_bytes = match &aligned_body {
            Value::Null => Vec::new(),
            Value::String(s) => s.as_bytes().to_vec(),
            other => serde_json::to_vec(other).unwrap_or_default(),
        };

        let mut resp = Response::new(Body::from(body_bytes));
        *resp.status_mut() = status;
        *resp.headers_mut() = resp_headers;
        resp
    } else {
        if let Ok(mut unmatched) = state.unmatched.lock() {
            let sig = scrub_text(&format!("{method} {}", normalize_rest_path(&path)));
            if unmatched.len() < 128 && !unmatched.contains(&sig) {
                unmatched.push(sig);
            }
        }
        let err_body = json!({
            "error": {
                "message": format!("No matching cassette for {method} {}", normalize_rest_path(&path)),
                "type": "NoSuchCassetteException",
                "code": 404
            }
        });
        let mut resp = Response::new(Body::from(
            serde_json::to_vec(&err_body).unwrap_or_default(),
        ));
        *resp.status_mut() = StatusCode::NOT_FOUND;
        resp.headers_mut().insert(
            HeaderName::from_static("content-type"),
            HeaderValue::from_static("application/json"),
        );
        resp
    }
}

/// When replaying an HTTP 200 Iceberg table commit (`POST`), aligns `metadata.table-uuid`
/// to any `assert-table-uuid` requirement sent by the client so repeated table creations
/// across multi-engine cassettes do not fail client-side UUID refresh checks.
fn align_asserted_table_uuid(
    method: &str,
    status: StatusCode,
    req_body_text: &str,
    resp_body: &Value,
) -> Value {
    if !status.is_success() || !method.eq_ignore_ascii_case("POST") {
        return resp_body.clone();
    }
    let Ok(req_json) = serde_json::from_str::<Value>(req_body_text) else {
        return resp_body.clone();
    };
    let asserted_uuid = req_json
        .get("requirements")
        .and_then(Value::as_array)
        .and_then(|reqs| {
            reqs.iter().find_map(|r| {
                if r.get("type").and_then(Value::as_str) == Some("assert-table-uuid") {
                    r.get("uuid").and_then(Value::as_str).map(str::to_string)
                } else {
                    None
                }
            })
        });
    let Some(expected_uuid) = asserted_uuid else {
        return resp_body.clone();
    };
    let mut updated = resp_body.clone();
    if let Some(meta) = updated.get_mut("metadata").and_then(Value::as_object_mut) {
        if meta.contains_key("table-uuid") {
            meta.insert("table-uuid".to_string(), Value::String(expected_uuid));
        }
    }
    updated
}

/// Running HTTP recording proxy handle.
pub struct RecordProxyHandle {
    addr: SocketAddr,
    shutdown_tx: Option<oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<()>>,
    recorded: Arc<AtomicUsize>,
}

impl RecordProxyHandle {
    /// Bound local socket address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// HTTP base URL (`http://127.0.0.1:<port>`).
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Number of recorded interactions persisted so far.
    pub fn recorded_count(&self) -> usize {
        self.recorded.load(Ordering::SeqCst)
    }

    /// Gracefully shuts down the recording proxy.
    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}

impl Drop for RecordProxyHandle {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

#[derive(Clone)]
struct RecordState {
    upstream_base: String,
    out_dir: PathBuf,
    client: reqwest::Client,
    seq: Arc<AtomicUsize>,
    seen: Arc<Mutex<HashSet<String>>>,
}

/// Starts a transparent HTTP/HTTPS recording proxy in front of `upstream`.
///
/// Every request/response pair is scrubbed and verified with [`crate::scrub::assert_no_secrets`]
/// before being persisted into `out_dir`.
pub async fn start_record_proxy(
    upstream: &str,
    listen_addr: &str,
    out_dir: &Path,
) -> Result<RecordProxyHandle, VcrError> {
    let parsed = Url::parse(upstream)
        .map_err(|e| VcrError::InvalidAddress(format!("invalid upstream URL `{upstream}`: {e}")))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(VcrError::InvalidAddress(format!(
            "upstream URL must be http or https: `{upstream}`"
        )));
    }
    std::fs::create_dir_all(out_dir)?;

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let seq = Arc::new(AtomicUsize::new(0));
    let state = RecordState {
        upstream_base: upstream.trim_end_matches('/').to_string(),
        out_dir: out_dir.to_path_buf(),
        client,
        seq: seq.clone(),
        seen: Arc::new(Mutex::new(HashSet::new())),
    };

    let app = Router::new().fallback(record_fallback).with_state(state);

    let listener = TcpListener::bind(listen_addr).await?;
    let addr = listener.local_addr()?;
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let task = tokio::spawn(async move {
        let server = axum::serve(listener, app).with_graceful_shutdown(async {
            let _ = shutdown_rx.await;
        });
        if let Err(err) = server.await {
            tracing::error!("record proxy error: {err}");
        }
    });

    Ok(RecordProxyHandle {
        addr,
        shutdown_tx: Some(shutdown_tx),
        task: Some(task),
        recorded: seq,
    })
}

async fn record_fallback(State(state): State<RecordState>, req: Request<Body>) -> Response<Body> {
    let method_axum = req.method().clone();
    let uri = req.uri().clone();
    let path_and_query = uri.path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
    let target_url = format!("{}{}", state.upstream_base, path_and_query);
    let query = parse_query(&uri);
    let req_headers_map = headers_to_map(req.headers());
    let req_body_bytes = to_bytes(req.into_body(), MAX_BODY_BYTES)
        .await
        .unwrap_or_default();

    let method_req = reqwest::Method::from_bytes(method_axum.as_str().as_bytes())
        .unwrap_or(reqwest::Method::GET);
    let mut forward = state.client.request(method_req, &target_url);
    for (k, v) in &req_headers_map {
        let lower = k.to_ascii_lowercase();
        if lower == "host"
            || lower == "content-length"
            || lower == "connection"
            || lower == "accept-encoding"
        {
            continue;
        }
        forward = forward.header(k, v);
    }
    if !req_body_bytes.is_empty() {
        forward = forward.body(req_body_bytes.clone());
    }

    match forward.send().await {
        Ok(upstream_resp) => {
            let status_u16 = upstream_resp.status().as_u16();
            let resp_headers_reqwest = upstream_resp.headers().clone();
            let resp_headers_map = reqwest_headers_to_map(&resp_headers_reqwest);
            let resp_bytes = upstream_resp.bytes().await.unwrap_or_default();

            let req_body_json = if req_body_bytes.is_empty() {
                None
            } else {
                Some(
                    serde_json::from_slice::<Value>(&req_body_bytes).unwrap_or_else(|_| {
                        Value::String(String::from_utf8_lossy(&req_body_bytes).into_owned())
                    }),
                )
            };
            let resp_body_json = if resp_bytes.is_empty() {
                Value::Null
            } else {
                serde_json::from_slice::<Value>(&resp_bytes).unwrap_or_else(|_| {
                    Value::String(String::from_utf8_lossy(&resp_bytes).into_owned())
                })
            };

            let norm_path = normalize_rest_path(uri.path());
            let mut match_headers = BTreeMap::new();
            if let Some(delegation) = req_headers_map.get("x-iceberg-access-delegation") {
                match_headers.insert(
                    "x-iceberg-access-delegation".to_string(),
                    delegation.clone(),
                );
            }
            let discriminators = extract_body_discriminators(
                method_axum.as_str(),
                &norm_path,
                req_body_json.as_ref(),
            );

            let dedup_key = serde_json::json!({
                "method": method_axum.as_str(),
                "path": &norm_path,
                "query": scrub_query(&query),
                "match_headers": scrub_headers(&match_headers),
                "discriminators": &discriminators,
                "status": status_u16,
            })
            .to_string();

            let is_new = state
                .seen
                .lock()
                .map(|mut guard| guard.insert(dedup_key))
                .unwrap_or(true);

            if is_new {
                let seq_num = state.seq.fetch_add(1, Ordering::SeqCst) + 1;
                let entry = CassetteEntry {
                    id: format!("recorded_{seq_num:03}"),
                    method: method_axum.as_str().to_string(),
                    path: norm_path,
                    query,
                    match_headers,
                    request_body_contains: discriminators,
                    status: status_u16,
                    request_headers: req_headers_map,
                    request_body: req_body_json,
                    response_headers: resp_headers_map.clone(),
                    response_body: resp_body_json,
                };

                if let Err(err) = write_cassette_entry(&state.out_dir, seq_num, &entry) {
                    tracing::error!("failed to persist scrubbed cassette: {err}");
                }
            }

            let mut resp = Response::new(Body::from(resp_bytes));
            *resp.status_mut() = StatusCode::from_u16(status_u16).unwrap_or(StatusCode::OK);
            for (k, v) in resp_headers_map {
                let lower = k.to_ascii_lowercase();
                if lower == "content-length"
                    || lower == "transfer-encoding"
                    || lower == "connection"
                {
                    continue;
                }
                if let (Ok(name), Ok(val)) = (
                    HeaderName::from_bytes(k.as_bytes()),
                    HeaderValue::from_str(&v),
                ) {
                    resp.headers_mut().insert(name, val);
                }
            }
            resp
        }
        Err(err) => {
            let body = json!({
                "error": {
                    "message": format!("Upstream proxy failure: {err}"),
                    "type": "BadGatewayException",
                    "code": 502
                }
            });
            let mut resp = Response::new(Body::from(serde_json::to_vec(&body).unwrap_or_default()));
            *resp.status_mut() = StatusCode::BAD_GATEWAY;
            resp.headers_mut().insert(
                HeaderName::from_static("content-type"),
                HeaderValue::from_static("application/json"),
            );
            resp
        }
    }
}

fn extract_body_discriminators(
    method: &str,
    normalized_path: &str,
    body: Option<&Value>,
) -> Vec<String> {
    if !method.eq_ignore_ascii_case("POST") {
        return Vec::new();
    }
    let Some(body_val) = body else {
        return Vec::new();
    };
    if normalized_path.ends_with("/tables") {
        if let Some(name) = body_val.get("name").and_then(Value::as_str) {
            return vec![name.to_string()];
        }
    } else if normalized_path.contains("/tables/") {
        let serialized = body_val.to_string();
        if serialized.contains("999999") {
            return vec!["999999".to_string()];
        }
        if serialized.contains("add-schema") {
            return vec!["add-schema".to_string()];
        }
    }
    Vec::new()
}

fn parse_query(uri: &Uri) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(q) = uri.query() {
        for (k, v) in url::form_urlencoded::parse(q.as_bytes()) {
            out.insert(k.into_owned(), v.into_owned());
        }
    }
    out
}

fn headers_to_map(headers: &HeaderMap) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (k, v) in headers {
        if let Ok(val) = v.to_str() {
            out.insert(k.as_str().to_ascii_lowercase(), val.to_string());
        }
    }
    out
}

fn reqwest_headers_to_map(headers: &reqwest::header::HeaderMap) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (k, v) in headers {
        if let Ok(val) = v.to_str() {
            out.insert(k.as_str().to_ascii_lowercase(), val.to_string());
        }
    }
    out
}

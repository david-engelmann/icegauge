//! Token-scrubbing Iceberg REST VCR proxy and offline replay server.

pub mod cassette;
pub mod error;
pub mod scrub;
pub mod server;

pub use cassette::{
    normalize_rest_path, write_cassette_entry, CassetteEntry, CassetteStore, ReplayRequest,
};
pub use error::VcrError;
pub use scrub::{
    assert_no_secrets, scrub_entry, scrub_header_value, scrub_headers, scrub_json, scrub_query,
    scrub_text, verify_cassette_dir, SCRUBBED_HOST, SCRUBBED_ORIGIN,
};
pub use server::{start_record_proxy, start_replay_server, RecordProxyHandle, ReplayServerHandle};

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::get;
    use axum::{Json, Router};
    use serde_json::json;
    use std::collections::BTreeMap;
    use tempfile::TempDir;
    use tokio::net::TcpListener;

    #[test]
    fn scrubs_authorization_headers_and_preserves_safe_headers() {
        assert_eq!(
            scrub_header_value("Authorization", "Bearer dapi0123456789abcdef0123"),
            "[REDACTED]"
        );
        assert_eq!(
            scrub_header_value("X-Databricks-Secret-Key", "super-secret"),
            "[REDACTED]"
        );
        assert_eq!(
            scrub_header_value("X-Iceberg-Access-Delegation", "vended-credentials"),
            "vended-credentials"
        );
        assert_eq!(
            scrub_header_value("Content-Type", "application/json"),
            "application/json"
        );
    }

    #[test]
    fn scrubs_oauth_vended_credentials_and_databricks_hosts() {
        let raw = json!({
            "access_token": "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJ1c2VyIn0.signature123456",
            "client_secret": "super-secret-value",
            "token_type": "Bearer",
            "location": "https://dbc-a1b2c3d4-e5f6.cloud.databricks.com/api/2.1/unity-catalog/iceberg-rest",
            "azure_url": "https://adb-1234567890.12.azuredatabricks.net/api/2.1/unity-catalog/iceberg-rest",
            "storage-credentials": [
                {
                    "prefix": "s3://uc-bucket/warehouse",
                    "config": {
                        "s3.access-key-id": "AKIAIOSFODNN7EXAMPLE",
                        "s3.secret-access-key": "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
                        "s3.session-token": "FwoGZXIvYXdzEBYaDHExampleSessionToken",
                        "adls.sas-token.account.dfs.core.windows.net": "sv=2022-11-02&sig=SuperSecretSig123%3D",
                        "gcs.oauth2.token": "ya29.a0AfB_byExampleGcsToken12345",
                        "sas_url": "https://acct.blob.core.windows.net/c?sv=2022&sig=RawSasSignatureValue"
                    }
                }
            ],
            "note": format!("Bearer dapi{}", "0123456789abcdef".repeat(2))
        });

        let scrubbed = scrub_json(&raw);
        let serialized = serde_json::to_string_pretty(&scrubbed).unwrap();
        assert_no_secrets(&serialized).expect("scrubbed JSON must contain zero leaked secrets");
        assert!(serialized.contains("https://catalog.example.test"));
        assert!(!serialized.contains("cloud.databricks.com"));
        assert!(!serialized.contains("azuredatabricks.net"));
        assert!(!serialized.contains("AKIAIOSFODNN7EXAMPLE"));
        assert!(!serialized.contains("ya29."));
        assert!(!serialized.contains("RawSasSignatureValue"));
    }

    #[test]
    fn assert_no_secrets_catches_leaks() {
        assert!(assert_no_secrets("https://my-ws.cloud.databricks.com/v1/config").is_err());
        assert!(assert_no_secrets(&format!(
            "Authorization: Bearer dapi{}",
            "0123456789abcdef0123"
        ))
        .is_err());
        assert!(assert_no_secrets(r#"{"s3.access-key-id": "AKIAIOSFODNN7EXAMPLE"}"#).is_err());
        assert!(assert_no_secrets(r#"{"gcs.oauth2.token": "ya29.secret_tok"}"#).is_err());
        assert!(assert_no_secrets("https://acct.blob.core.windows.net/x?sig=abc123").is_err());
    }

    #[tokio::test]
    async fn offline_record_proxy_and_replay_roundtrip() {
        // Spin up an in-process mock upstream returning sensitive fields.
        let mock_app = Router::new().route(
            "/api/2.1/unity-catalog/iceberg-rest/v1/config",
            get(|| async {
                Json(json!({
                    "defaults": {
                        "workspace": "https://dbc-9999.cloud.databricks.com",
                        "s3.access-key-id": "AKIAIOSFODNN7EXAMPLE",
                        "s3.secret-access-key": "secret-key-material",
                        "s3.session-token": "session-tok-material"
                    },
                    "overrides": {
                        "prefix": "main"
                    }
                }))
            }),
        );
        let mock_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mock_addr = mock_listener.local_addr().unwrap();
        let mock_task = tokio::spawn(async move {
            let _ = axum::serve(mock_listener, mock_app).await;
        });

        let temp = TempDir::new().unwrap();
        let upstream_url = format!("http://{mock_addr}/api/2.1/unity-catalog/iceberg-rest");
        let proxy = start_record_proxy(&upstream_url, "127.0.0.1:0", temp.path())
            .await
            .unwrap();

        let client = reqwest::Client::new();
        let resp = client
            .get(format!("{}/v1/config?warehouse=main", proxy.url()))
            .header("Authorization", "Bearer dapi0123456789abcdef0123456789")
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), 200);
        assert_eq!(proxy.recorded_count(), 1);
        proxy.shutdown().await;
        mock_task.abort();

        // Verify disk cassette is completely scrubbed.
        let files: Vec<_> = std::fs::read_dir(temp.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1);
        let disk_raw = std::fs::read_to_string(&files[0]).unwrap();
        assert_no_secrets(&disk_raw).expect("persisted cassette must be secret-free");
        assert!(disk_raw.contains("https://catalog.example.test"));

        // Replay the recorded cassette completely offline.
        let replay = start_replay_server(temp.path(), "127.0.0.1:0")
            .await
            .unwrap();
        let replay_resp = client
            .get(format!("{}/v1/config?warehouse=main", replay.url()))
            .send()
            .await
            .unwrap();
        assert_eq!(replay_resp.status(), 200);
        let body: serde_json::Value = replay_resp.json().await.unwrap();
        assert_eq!(body["overrides"]["prefix"], "main");
        assert_eq!(body["defaults"]["s3.access-key-id"], "[REDACTED]");
        assert_eq!(
            body["defaults"]["workspace"],
            "https://catalog.example.test"
        );
        replay.shutdown().await;
    }

    #[test]
    fn cassette_store_matches_headers_and_body_specificity() {
        let e1 = CassetteEntry {
            id: "base".into(),
            method: "GET".into(),
            path: "/v1/main/namespaces/ns/tables/t".into(),
            query: BTreeMap::new(),
            match_headers: BTreeMap::new(),
            request_body_contains: vec![],
            status: 200,
            request_headers: BTreeMap::new(),
            request_body: None,
            response_headers: BTreeMap::new(),
            response_body: json!({"vended": false}),
        };
        let mut h = BTreeMap::new();
        h.insert(
            "x-iceberg-access-delegation".into(),
            "vended-credentials".into(),
        );
        let e2 = CassetteEntry {
            id: "vended".into(),
            method: "GET".into(),
            path: "/v1/main/namespaces/ns/tables/t".into(),
            query: BTreeMap::new(),
            match_headers: h,
            request_body_contains: vec![],
            status: 200,
            request_headers: BTreeMap::new(),
            request_body: None,
            response_headers: BTreeMap::new(),
            response_body: json!({"vended": true}),
        };

        let store = CassetteStore::from_entries(vec![e1, e2]);
        let empty_q = BTreeMap::new();
        let empty_h = BTreeMap::new();
        let m1 = store
            .find_match(&ReplayRequest {
                method: "GET",
                path: "/v1/main/namespaces/ns/tables/t",
                query: &empty_q,
                headers: &empty_h,
                body_text: "",
            })
            .unwrap();
        assert_eq!(m1.id, "base");

        let mut req_h = BTreeMap::new();
        req_h.insert(
            "x-iceberg-access-delegation".into(),
            "vended-credentials".into(),
        );
        let m2 = store
            .find_match(&ReplayRequest {
                method: "GET",
                path: "/v1/main/namespaces/ns/tables/t",
                query: &empty_q,
                headers: &req_h,
                body_text: "",
            })
            .unwrap();
        assert_eq!(m2.id, "vended");
    }

    #[test]
    fn synthetic_uc_cassettes_load_and_have_no_leaked_secrets() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../cassettes/synthetic-uc");
        let store = CassetteStore::load_dir(&dir).expect("load synthetic-uc cassettes");
        assert!(
            store.len() >= 16,
            "expected at least 16 synthetic cassettes"
        );
        let verified = verify_cassette_dir(&dir).expect("synthetic cassettes must be secret-free");
        assert_eq!(verified, store.len());
    }

    #[test]
    fn scrubs_query_params_and_databricks_org_id_header() {
        assert_eq!(
            scrub_header_value("X-Databricks-Org-Id", "9876543210"),
            "[REDACTED]"
        );

        let mut query = BTreeMap::new();
        query.insert(
            "origin".into(),
            "https://dbc-abc123.cloud.databricks.com/sql".into(),
        );
        query.insert(
            "access_token".into(),
            format!("dapi{}", "0123456789abcdef".repeat(2)),
        );
        query.insert("sig".into(), "RawSasSignatureSecret".into());

        let mut match_headers = BTreeMap::new();
        match_headers.insert("Authorization".into(), "Bearer secret-tok".into());

        let entry = CassetteEntry {
            id: "q".into(),
            method: "GET".into(),
            path: "/v1/config".into(),
            query,
            match_headers,
            request_body_contains: vec![],
            status: 200,
            request_headers: BTreeMap::new(),
            request_body: None,
            response_headers: BTreeMap::new(),
            response_body: json!({"ok": true}),
        };

        let scrubbed = scrub_entry(&entry);
        assert_eq!(
            scrubbed.query.get("origin").map(String::as_str),
            Some("https://catalog.example.test/sql")
        );
        assert_eq!(
            scrubbed.query.get("access_token").map(String::as_str),
            Some("[REDACTED]")
        );
        assert_eq!(
            scrubbed.query.get("sig").map(String::as_str),
            Some("[REDACTED]")
        );
        assert_eq!(
            scrubbed
                .match_headers
                .get("authorization")
                .map(String::as_str),
            Some("[REDACTED]")
        );
    }

    #[tokio::test]
    async fn replay_server_exposes_health_and_returns_404_error_model() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../cassettes/synthetic-uc");
        let replay = start_replay_server(&dir, "127.0.0.1:0").await.unwrap();
        let client = reqwest::Client::new();

        let health = client
            .get(format!("{}/_icegauge/health", replay.url()))
            .send()
            .await
            .unwrap();
        assert_eq!(health.status(), 200);
        let hjson: serde_json::Value = health.json().await.unwrap();
        assert_eq!(hjson["status"], "ok");
        assert!(hjson["cassettes"].as_u64().unwrap() >= 16);

        let missing = client
            .get(format!("{}/v1/main/namespaces/missing_ns", replay.url()))
            .send()
            .await
            .unwrap();
        assert_eq!(missing.status(), 404);
        let err_json: serde_json::Value = missing.json().await.unwrap();
        assert_eq!(err_json["error"]["type"], "NoSuchCassetteException");
        assert_eq!(err_json["error"]["code"], 404);

        replay.shutdown().await;
    }

    #[tokio::test]
    async fn record_proxy_deduplicates_and_discriminates_post_requests() {
        use axum::routing::post;

        let mock_app = Router::new()
            .route(
                "/v1/main/namespaces/ns/tables",
                post(|Json(body): Json<serde_json::Value>| async move {
                    let name = body["name"].as_str().unwrap_or("unknown");
                    Json(json!({ "recorded_table": name }))
                }),
            )
            .route(
                "/v1/main/namespaces/ns/tables/orders_v2",
                post(|Json(body): Json<serde_json::Value>| async move {
                    if body.to_string().contains("999999") {
                        (
                            axum::http::StatusCode::CONFLICT,
                            Json(json!({"error": {"type": "CommitFailedException", "code": 409, "message": "conflict"}})),
                        )
                    } else {
                        (
                            axum::http::StatusCode::OK,
                            Json(json!({"evolved": true})),
                        )
                    }
                }),
            );

        let mock_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mock_addr = mock_listener.local_addr().unwrap();
        let mock_task = tokio::spawn(async move {
            let _ = axum::serve(mock_listener, mock_app).await;
        });

        let temp = TempDir::new().unwrap();
        let proxy = start_record_proxy(&format!("http://{mock_addr}"), "127.0.0.1:0", temp.path())
            .await
            .unwrap();
        let client = reqwest::Client::new();

        // Send 2 distinct table creates + 1 duplicate create
        for name in ["orders_v2_tck", "clustered_v3", "orders_v2_tck"] {
            let r = client
                .post(format!("{}/v1/main/namespaces/ns/tables", proxy.url()))
                .json(&json!({"name": name}))
                .send()
                .await
                .unwrap();
            assert_eq!(r.status(), 200);
        }

        // Send 2 distinct commits on orders_v2 (schema evolution vs 409 conflict)
        let r_evo = client
            .post(format!(
                "{}/v1/main/namespaces/ns/tables/orders_v2",
                proxy.url()
            ))
            .json(&json!({"updates": [{"action": "add-schema"}]}))
            .send()
            .await
            .unwrap();
        assert_eq!(r_evo.status(), 200);

        let r_conf = client
            .post(format!(
                "{}/v1/main/namespaces/ns/tables/orders_v2",
                proxy.url()
            ))
            .json(&json!({"requirements": [{"snapshot-id": 999999}]}))
            .send()
            .await
            .unwrap();
        assert_eq!(r_conf.status(), 409);

        assert_eq!(proxy.recorded_count(), 4);
        proxy.shutdown().await;
        mock_task.abort();

        // Replay the deduplicated cassettes and verify discriminator matching works
        let replay = start_replay_server(temp.path(), "127.0.0.1:0")
            .await
            .unwrap();
        let rep_c = client
            .post(format!("{}/v1/main/namespaces/ns/tables", replay.url()))
            .json(&json!({"name": "clustered_v3"}))
            .send()
            .await
            .unwrap()
            .json::<serde_json::Value>()
            .await
            .unwrap();
        assert_eq!(rep_c["recorded_table"], "clustered_v3");

        let rep_conf = client
            .post(format!(
                "{}/v1/main/namespaces/ns/tables/orders_v2",
                replay.url()
            ))
            .json(&json!({"requirements": [{"snapshot-id": 999999}]}))
            .send()
            .await
            .unwrap();
        assert_eq!(rep_conf.status(), 409);

        replay.shutdown().await;
    }

    #[tokio::test]
    async fn replay_aligns_table_uuid_on_commit_and_preserves_409() {
        let dir = TempDir::new().unwrap();
        let commit_cassette = CassetteEntry {
            id: "commit_001".into(),
            method: "POST".into(),
            path: "/v1/catalogs/uc/namespaces/ns/tables/orders_v2_tck".into(),
            query: Default::default(),
            match_headers: Default::default(),
            request_body_contains: vec!["add-schema".into()],
            status: 200,
            request_headers: Default::default(),
            request_body: None,
            response_headers: Default::default(),
            response_body: json!({
                "metadata-location": "r2://bucket/meta.json",
                "metadata": {
                    "format-version": 2,
                    "table-uuid": "00000000-0000-0000-0000-000000000001"
                }
            }),
        };
        let conflict_cassette = CassetteEntry {
            id: "conflict_002".into(),
            method: "POST".into(),
            path: "/v1/catalogs/uc/namespaces/ns/tables/orders_v2_tck".into(),
            query: Default::default(),
            match_headers: Default::default(),
            request_body_contains: vec!["999999".into()],
            status: 409,
            request_headers: Default::default(),
            request_body: None,
            response_headers: Default::default(),
            response_body: json!({
                "error": {
                    "code": 409,
                    "type": "CommitFailedException",
                    "message": "conflict"
                }
            }),
        };
        write_cassette_entry(dir.path(), 1, &commit_cassette).unwrap();
        write_cassette_entry(dir.path(), 2, &conflict_cassette).unwrap();

        let replay = start_replay_server(dir.path(), "127.0.0.1:0")
            .await
            .unwrap();
        let client = reqwest::Client::new();

        let health = client
            .get(format!("{}/health", replay.url()))
            .send()
            .await
            .unwrap();
        assert_eq!(health.status(), 200);

        let aligned_uuid = "93ba0246-1fa9-4679-9fa5-dd548d0d6a6f";
        let commit_resp = client
            .post(format!(
                "{}/v1/catalogs/uc/namespaces/ns/tables/orders_v2_tck",
                replay.url()
            ))
            .json(&json!({
                "requirements": [{"type": "assert-table-uuid", "uuid": aligned_uuid}],
                "updates": [{"action": "add-schema"}]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(commit_resp.status(), 200);
        let body: serde_json::Value = commit_resp.json().await.unwrap();
        assert_eq!(body["metadata"]["table-uuid"], aligned_uuid);

        let err_resp = client
            .post(format!(
                "{}/v1/catalogs/uc/namespaces/ns/tables/orders_v2_tck",
                replay.url()
            ))
            .json(&json!({
                "requirements": [{"type": "assert-table-uuid", "uuid": aligned_uuid}, {"snapshot-id": 999999}],
                "updates": []
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(err_resp.status(), 409);

        let cov: serde_json::Value = client
            .get(format!("{}/_icegauge/coverage", replay.url()))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(cov["total_cassettes"], 2);
        assert_eq!(cov["hit_cassettes"], 2);
        assert_eq!(cov["missed_cassettes"], 0);

        let miss_resp = client
            .get(format!("{}/v1/unknown/path", replay.url()))
            .send()
            .await
            .unwrap();
        assert_eq!(miss_resp.status(), 404);
        let snap = replay.coverage_snapshot();
        assert_eq!(
            snap["unmatched_requests"][0],
            serde_json::json!("GET /v1/unknown/path")
        );

        replay.shutdown().await;
    }

    mod prop {
        use super::*;
        use crate::cassette::{normalize_rest_path, ReplayRequest};
        use proptest::prelude::*;
        use std::collections::BTreeMap;

        proptest! {
            #[test]
            fn malformed_cassette_json_and_paths_never_panic(raw in ".*") {
                let _ = serde_json::from_str::<CassetteEntry>(&raw);
                let norm = normalize_rest_path(&raw);
                assert!(!norm.contains('?'));
            }

            #[test]
            fn cassette_store_matcher_never_panics_on_arbitrary_inputs(
                method in "(GET|POST|PUT|DELETE|PATCH|HEAD)",
                path in "/?[A-Za-z0-9_./?=&-]{0,120}",
                qk in "[A-Za-z0-9_-]{1,12}",
                qv in ".*",
                hk in "[A-Za-z0-9_-]{1,16}",
                hv in ".*",
                body in ".*"
            ) {
                let store = CassetteStore::from_entries(vec![CassetteEntry {
                    id: "prop_1".into(),
                    method: "GET".into(),
                    path: "/v1/config".into(),
                    query: BTreeMap::from([("warehouse".into(), "main".into())]),
                    match_headers: BTreeMap::new(),
                    request_body_contains: vec!["orders_v2".into()],
                    status: 200,
                    request_headers: BTreeMap::new(),
                    request_body: None,
                    response_headers: BTreeMap::new(),
                    response_body: json!({"defaults": {}}),
                }]);
                let query = BTreeMap::from([(qk, qv)]);
                let headers = BTreeMap::from([(hk, hv)]);
                let req = ReplayRequest {
                    method: &method,
                    path: &path,
                    query: &query,
                    headers: &headers,
                    body_text: &body,
                };
                let _ = store.find_match(&req);
            }
        }
    }
}

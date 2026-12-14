//! Offline end-to-end integration tests running `icegauge-engines` against `icegauge-vcr`
//! replaying `cassettes/synthetic-uc/` with zero network calls.

use icegauge_engines::{run_suite, EngineKind, EngineRunConfig};
use icegauge_spec::{render_markdown_report, CatalogProfile, CheckStatus, CheckSuite};
use icegauge_vcr::{assert_no_secrets, start_replay_server};
use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[tokio::test]
async fn offline_replay_runs_all_engines_and_renders_matrix() {
    let root = workspace_root();
    let cassettes_dir = root.join("cassettes/synthetic-uc");

    // Verify all synthetic cassettes contain zero leaked secrets.
    for entry in std::fs::read_dir(&cassettes_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let raw = std::fs::read_to_string(&path).unwrap();
            assert_no_secrets(&raw).unwrap_or_else(|leaks| {
                panic!("leaked secret in {}: {leaks:?}", path.display());
            });
        }
    }

    let server = start_replay_server(&cassettes_dir, "127.0.0.1:0")
        .await
        .expect("start replay server");

    let profile = CatalogProfile::from_file(&root.join("profiles/synthetic-uc.toml"))
        .expect("parse synthetic-uc.toml")
        .with_catalog_uri(server.url());

    let engines = vec![
        EngineKind::IcebergRust,
        EngineKind::DataFusion,
        EngineKind::DuckDb,
        EngineKind::PyIceberg,
    ];
    let report = run_suite(
        &profile,
        &engines,
        &EngineRunConfig {
            iterations: 2,
            ..Default::default()
        },
    )
    .await
    .expect("run conformance suite");

    server.shutdown().await;

    assert_eq!(report.engines.len(), 4);
    assert_eq!(report.outcomes.len(), 17 * 4);

    // Verify all 5 suites are represented in native Rust driver outcomes.
    for suite in CheckSuite::all() {
        assert!(
            report
                .outcomes
                .iter()
                .any(|o| o.engine == "iceberg-rust" && o.suite == *suite),
            "missing suite {suite:?} for iceberg-rust"
        );
    }

    // Verify iceberg-rust core v2, v3, and vended credential checks passed.
    for expected_pass in [
        "disc.config",
        "disc.oauth_token",
        "disc.list_namespaces",
        "v2.create_table",
        "v2.load_table",
        "v2.schema_evolution",
        "v2.snapshot_history",
        "v3.metadata_parse",
        "v3.deletion_vectors",
        "v3.row_lineage",
        "v3.variant_type",
        "v3.partition_to_liquid_clustering",
        "cred.vended_credentials",
        "conc.optimistic_conflict",
    ] {
        let outcome = report
            .outcomes
            .iter()
            .find(|o| o.engine == "iceberg-rust" && o.check_id == expected_pass)
            .unwrap_or_else(|| panic!("missing iceberg-rust outcome `{expected_pass}`"));
        assert_eq!(
            outcome.status,
            CheckStatus::Pass,
            "expected Pass for iceberg-rust {expected_pass}, got {:?} ({:?})",
            outcome.status,
            outcome.stderr_excerpt
        );
    }

    // Verify DataFusion planned v2 & v3 tables and tested Spark view dialect.
    let df_v2 = report
        .outcomes
        .iter()
        .find(|o| o.engine == "datafusion" && o.check_id == "v2.load_table")
        .unwrap();
    assert_eq!(
        df_v2.status,
        CheckStatus::Pass,
        "{:?}",
        df_v2.stderr_excerpt
    );

    let df_v3 = report
        .outcomes
        .iter()
        .find(|o| o.engine == "datafusion" && o.check_id == "v3.metadata_parse")
        .unwrap();
    assert_eq!(
        df_v3.status,
        CheckStatus::Pass,
        "{:?}",
        df_v3.stderr_excerpt
    );

    // Verify exact 409 CommitFailedException and 403 ForbiddenException ErrorModel capture.
    let conflict = report
        .outcomes
        .iter()
        .find(|o| o.engine == "iceberg-rust" && o.check_id == "conc.optimistic_conflict")
        .unwrap();
    assert_eq!(conflict.http_status, Some(409));
    assert_eq!(
        conflict
            .error_model
            .as_ref()
            .and_then(|e| e.pointer("/error/type"))
            .and_then(|v| v.as_str()),
        Some("CommitFailedException")
    );

    let abac = report
        .outcomes
        .iter()
        .find(|o| o.engine == "iceberg-rust" && o.check_id == "abac.row_filter_column_mask")
        .unwrap();
    assert_eq!(abac.status, CheckStatus::Fail);
    assert_eq!(abac.http_status, Some(403));
    assert_eq!(
        abac.error_model
            .as_ref()
            .and_then(|e| e.pointer("/error/type"))
            .and_then(|v| v.as_str()),
        Some("ForbiddenException")
    );

    // Verify Markdown compatibility matrix formatting & footnotes.
    let md = render_markdown_report(&report);
    assert!(md.contains("# icegauge Compatibility Matrix"));
    assert!(md.contains("| `iceberg-rust` |"));
    assert!(md.contains("| `datafusion` |"));
    assert!(md.contains("CommitFailedException"));
    assert!(md.contains("ForbiddenException"));
    assert!(md.contains("## Error & Diagnostic Footnotes"));
}

#[tokio::test]
async fn offline_replay_databricks_r2_and_s3_cassettes() {
    use icegauge_spec::{render_html_report, render_json_report};

    let root = workspace_root();

    for (cassette_sub, warehouse, expect_v2_create_status, expect_cred_status) in [
        (
            "cassettes/databricks-uc-v3",
            "icegauge_r2",
            CheckStatus::Pass,
            CheckStatus::Unsupported,
        ),
        (
            "cassettes/databricks-uc-v3-s3",
            "icegauge_s3",
            CheckStatus::Fail,
            CheckStatus::Unsupported,
        ),
    ] {
        let dir = root.join(cassette_sub);
        let server = start_replay_server(&dir, "127.0.0.1:0")
            .await
            .expect("start databricks cassette replay server");

        let profile = CatalogProfile {
            name: format!("offline-{warehouse}"),
            catalog_uri: server.url(),
            warehouse: warehouse.to_string(),
            namespace: "icegauge_tck".to_string(),
            auth_mode: "none".to_string(),
            vended_credentials: true,
            enable_v3_checks: true,
            enable_view_checks: true,
            enable_abac_checks: true,
            prefix: Some(format!("catalogs/{warehouse}")),
        };

        let report = run_suite(
            &profile,
            &[EngineKind::IcebergRust, EngineKind::DataFusion],
            &EngineRunConfig {
                iterations: 1,
                ..Default::default()
            },
        )
        .await
        .expect("run replay against databricks cassette");
        server.shutdown().await;

        let find = |cid: &str| {
            report
                .outcomes
                .iter()
                .find(|o| o.engine == "iceberg-rust" && o.check_id == cid)
                .unwrap_or_else(|| panic!("{cassette_sub}: missing iceberg-rust `{cid}`"))
        };

        assert_eq!(find("disc.oauth_token").status, CheckStatus::Unsupported);
        assert_eq!(find("v2.create_table").status, expect_v2_create_status);
        assert_eq!(find("v3.deletion_vectors").status, CheckStatus::Pass);
        assert_eq!(find("cred.vended_credentials").status, expect_cred_status);
        assert_eq!(
            find("abac.row_filter_column_mask").status,
            CheckStatus::Pass
        );

        for rendered in [
            render_json_report(&report).unwrap(),
            render_markdown_report(&report),
            render_html_report(&report),
        ] {
            assert_no_secrets(&rendered).unwrap_or_else(|leaks| {
                panic!("{cassette_sub} leaked in rendered output: {leaks:?}")
            });
        }
    }
}

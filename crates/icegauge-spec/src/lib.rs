//! Conformance check registry, catalog profiles, and report schemas.

pub mod checks;
pub mod diff;
pub mod error;
pub mod profile;
pub mod report;
pub mod scrub;

pub use checks::{all_checks, checks_for_profile, find_check, CheckSpec, CheckSuite};
pub use diff::{
    diff_reports, render_diff_html, render_diff_json, render_diff_markdown, DiffEntry, DiffKind,
    DiffSummary, ReportDiff,
};
pub use error::SpecError;
pub use profile::CatalogProfile;
pub use report::{
    escape_html, format_inline_code, percentile_ms, render_badge_svg, render_html_report,
    render_json_report, render_junit_report, render_markdown_report, summarize_engines,
    truncate_excerpt, CheckEvidence, CheckOutcome, CheckStatus, ConformanceReport, EngineSummary,
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_unity_catalog_and_polaris_profiles() {
        let uc_raw = include_str!("../../../profiles/unity-catalog.toml");
        let uc: CatalogProfile = toml::from_str(uc_raw).unwrap();
        assert_eq!(uc.name, "unity-catalog");
        assert!(uc.enable_v3_checks);
        assert!(uc.enable_view_checks);
        assert!(uc.enable_abac_checks);
        assert!(uc.vended_credentials);

        let polaris_raw = include_str!("../../../profiles/local-polaris.toml");
        let polaris: CatalogProfile = toml::from_str(polaris_raw).unwrap();
        assert_eq!(polaris.name, "local-polaris");
        assert!(!polaris.enable_abac_checks);
        assert!(!polaris.vended_credentials);

        let synthetic_raw = include_str!("../../../profiles/synthetic-uc.toml");
        let synthetic: CatalogProfile = toml::from_str(synthetic_raw).unwrap();
        assert_eq!(synthetic.name, "synthetic-uc");
        assert!(synthetic.vended_credentials);

        let lakekeeper_raw = include_str!("../../../profiles/lakekeeper.toml");
        let lakekeeper: CatalogProfile = toml::from_str(lakekeeper_raw).unwrap();
        assert_eq!(lakekeeper.name, "lakekeeper");
        assert!(lakekeeper.enable_v3_checks);

        for (raw, expected_name) in [
            (
                include_str!("../../../profiles/aws-s3-tables.toml"),
                "aws-s3-tables",
            ),
            (include_str!("../../../profiles/nessie.toml"), "nessie"),
            (
                include_str!("../../../profiles/gravitino.toml"),
                "gravitino",
            ),
        ] {
            let prof: CatalogProfile = toml::from_str(raw).unwrap();
            assert_eq!(prof.name, expected_name);
        }
    }

    #[test]
    fn diff_junit_and_badge_render_cleanly_and_scrub_secrets() {
        let base_outcomes = vec![
            CheckOutcome {
                check_id: "disc.config".into(),
                suite: CheckSuite::Discovery,
                engine: "iceberg-rust".into(),
                engine_version: "0.11.0".into(),
                status: CheckStatus::Pass,
                p50_ms: 1.0,
                p95_ms: 1.5,
                http_status: Some(200),
                error_model: None,
                stderr_excerpt: None,
                notes: None,
                evidence: None,
            },
            CheckOutcome {
                check_id: "v2.create_table".into(),
                suite: CheckSuite::V2Core,
                engine: "iceberg-rust".into(),
                engine_version: "0.11.0".into(),
                status: CheckStatus::Fail,
                p50_ms: 4.0,
                p95_ms: 5.0,
                http_status: Some(403),
                error_model: None,
                stderr_excerpt: Some("Forbidden".into()),
                notes: None,
                evidence: None,
            },
        ];
        let cand_outcomes = vec![
            CheckOutcome {
                check_id: "disc.config".into(),
                suite: CheckSuite::Discovery,
                engine: "iceberg-rust".into(),
                engine_version: "0.11.0".into(),
                status: CheckStatus::Fail,
                p50_ms: 3.5,
                p95_ms: 4.0,
                http_status: Some(500),
                error_model: None,
                stderr_excerpt: Some("secret AKIAIOSFODNN7EXAMPLE leaked".into()),
                notes: None,
                evidence: None,
            },
            CheckOutcome {
                check_id: "v2.create_table".into(),
                suite: CheckSuite::V2Core,
                engine: "iceberg-rust".into(),
                engine_version: "0.11.0".into(),
                status: CheckStatus::Pass,
                p50_ms: 2.0,
                p95_ms: 2.5,
                http_status: Some(200),
                error_model: None,
                stderr_excerpt: None,
                notes: None,
                evidence: None,
            },
        ];
        let base = ConformanceReport {
            schema_version: "1.0".into(),
            generated_at: "2026-12-13T00:00:00Z".into(),
            profile_name: "base".into(),
            catalog_uri: "http://127.0.0.1:8181".into(),
            warehouse: "r2".into(),
            namespace: "ns".into(),
            engines: summarize_engines(
                &[("iceberg-rust".into(), "0.11.0".into(), true)],
                &base_outcomes,
            ),
            outcomes: base_outcomes,
        };
        let cand = ConformanceReport {
            schema_version: "1.0".into(),
            generated_at: "2026-12-14T00:00:00Z".into(),
            profile_name: "cand".into(),
            catalog_uri: "http://127.0.0.1:8181".into(),
            warehouse: "s3".into(),
            namespace: "ns".into(),
            engines: summarize_engines(
                &[("iceberg-rust".into(), "0.11.0".into(), true)],
                &cand_outcomes,
            ),
            outcomes: cand_outcomes,
        };

        let diff = diff_reports(&base, &cand);
        assert_eq!(diff.summary.regressions, 1);
        assert_eq!(diff.summary.fixed, 1);
        let diff_md = render_diff_markdown(&diff);
        let diff_html = render_diff_html(&diff);
        let diff_json = render_diff_json(&diff).unwrap();
        let junit = render_junit_report(&cand);
        let badge = render_badge_svg(&cand);

        assert!(diff_md.contains("REGRESSION"));
        assert!(diff_html.contains("icegauge Conformance Diff"));
        assert!(junit.contains("<testsuites"));
        assert!(junit.contains("<failure"));
        assert!(badge.contains("<svg"));
        for rendered in [&diff_md, &diff_html, &diff_json, &junit, &badge] {
            scrub::assert_no_secrets(rendered).expect("new format must not leak secrets");
            assert!(!rendered.contains("AKIAIOSFODNN7EXAMPLE"));
        }
    }

    #[test]
    fn resolves_env_vars_in_catalog_uri() {
        std::env::set_var("ICEGAUGE_TEST_HOST", "workspace.example.test");
        let mut prof: CatalogProfile =
            toml::from_str(include_str!("../../../profiles/unity-catalog.toml")).unwrap();
        prof.catalog_uri =
            "https://${ICEGAUGE_TEST_HOST}/api/2.1/unity-catalog/iceberg-rest".into();
        let resolved = prof.resolved_catalog_uri().unwrap();
        assert_eq!(
            resolved,
            "https://workspace.example.test/api/2.1/unity-catalog/iceberg-rest"
        );
    }

    #[test]
    fn registry_covers_all_five_suites() {
        let checks = all_checks();
        for suite in CheckSuite::all() {
            assert!(
                checks.iter().any(|c| c.suite == *suite),
                "missing checks for suite {suite:?}"
            );
        }
        assert!(checks.iter().any(|c| c.id == "v3.deletion_vectors"));
        assert!(checks.iter().any(|c| c.id == "v3.row_lineage"));
        assert!(checks.iter().any(|c| c.id == "v3.variant_type"));
        assert!(checks
            .iter()
            .any(|c| c.id == "v3.partition_to_liquid_clustering"));
        assert!(checks.iter().any(|c| c.id == "views.list_and_load"));
        assert!(checks.iter().any(|c| c.id == "cred.vended_credentials"));
        assert!(checks.iter().any(|c| c.id == "conc.optimistic_conflict"));
        assert!(checks.iter().any(|c| c.id == "abac.row_filter_column_mask"));
    }

    #[test]
    fn percentile_calculation_handles_edge_cases() {
        assert_eq!(percentile_ms(&[], 50.0), 0.0);
        assert_eq!(percentile_ms(&[12.345], 95.0), 12.35);
        let samples = [10.0, 20.0, 30.0, 40.0, 50.0, 100.0];
        assert_eq!(percentile_ms(&samples, 50.0), 30.0);
        assert_eq!(percentile_ms(&samples, 95.0), 100.0);
    }

    #[test]
    fn markdown_report_renders_matrix_and_error_footnotes() {
        let outcomes = vec![
            CheckOutcome {
                check_id: "disc.config".into(),
                suite: CheckSuite::Discovery,
                engine: "iceberg-rust".into(),
                engine_version: "0.11.0".into(),
                status: CheckStatus::Pass,
                p50_ms: 1.5,
                p95_ms: 2.8,
                http_status: Some(200),
                error_model: None,
                stderr_excerpt: None,
                notes: None,
                evidence: None,
            },
            CheckOutcome {
                check_id: "abac.row_filter_column_mask".into(),
                suite: CheckSuite::ConcurrencyAndAbac,
                engine: "iceberg-rust".into(),
                engine_version: "0.11.0".into(),
                status: CheckStatus::Fail,
                p50_ms: 4.1,
                p95_ms: 5.2,
                http_status: Some(403),
                error_model: Some(json!({
                    "error": {
                        "message": "User lacks SELECT privilege under ABAC policy",
                        "type": "ForbiddenException",
                        "code": 403
                    }
                })),
                stderr_excerpt: Some("HTTP 403 ForbiddenException".into()),
                notes: None,
                evidence: None,
            },
        ];
        let engines =
            summarize_engines(&[("iceberg-rust".into(), "0.11.0".into(), true)], &outcomes);
        let report = ConformanceReport {
            schema_version: "1.0".into(),
            generated_at: "2026-12-10T12:00:00Z".into(),
            profile_name: "synthetic-uc".into(),
            catalog_uri: "http://127.0.0.1:8181".into(),
            warehouse: "main".into(),
            namespace: "icegauge_tck".into(),
            engines,
            outcomes,
        };
        let md = render_markdown_report(&report);
        assert!(md.contains("| `iceberg-rust` | `0.11.0` | yes | 1 | 1 | 0 | 0 |"));
        assert!(md.contains("PASS (1.50/2.80 ms)"));
        assert!(md.contains("FAIL (4.10/5.20 ms) [^1]"));
        assert!(md.contains("HTTP 403"));
        assert!(md.contains("ForbiddenException"));
    }

    #[test]
    fn markdown_escapes_backticks_and_truncates_long_stderr() {
        assert_eq!(format_inline_code("plain text"), "`plain text`");
        assert_eq!(
            format_inline_code("Python module `duckdb` missing"),
            "``Python module `duckdb` missing``"
        );
        assert_eq!(format_inline_code("`wrapped`"), "`` `wrapped` ``");

        let long_msg = "x".repeat(300);
        let truncated = truncate_excerpt(&long_msg, 220);
        assert_eq!(truncated.chars().count(), 220);
        assert!(truncated.ends_with("..."));
    }

    #[test]
    fn html_report_escapes_content_and_renders_matrix() {
        let outcomes = vec![CheckOutcome {
            check_id: "abac.row_filter_column_mask".into(),
            suite: CheckSuite::ConcurrencyAndAbac,
            engine: "iceberg-rust".into(),
            engine_version: "0.11.0".into(),
            status: CheckStatus::Fail,
            p50_ms: 1.2,
            p95_ms: 2.3,
            http_status: Some(403),
            error_model: Some(json!({
                "error": {
                    "message": "Denied <script>alert(1)</script>",
                    "type": "ForbiddenException",
                    "code": 403
                }
            })),
            stderr_excerpt: Some("HTTP 403 <tag>".into()),
            notes: Some("ABAC denied".into()),
            evidence: None,
        }];
        let engines =
            summarize_engines(&[("iceberg-rust".into(), "0.11.0".into(), true)], &outcomes);
        let report = ConformanceReport {
            schema_version: "1.0".into(),
            generated_at: "2026-12-10T12:00:00Z".into(),
            profile_name: "synthetic-uc".into(),
            catalog_uri: "http://127.0.0.1:8181".into(),
            warehouse: "main".into(),
            namespace: "icegauge_tck".into(),
            engines,
            outcomes,
        };
        let html = render_html_report(&report);
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("ForbiddenException"));
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("id=\"theme-toggle\""));
        assert!(html.contains("id=\"search-input\""));
        assert!(html.contains("data-status-btn=\"fail\""));
        assert!(html.contains("class=\"bar-fail\""));
        assert!(html.contains("copyEvidence(this)"));
        scrub::assert_no_secrets(&html).expect("rendered html has no secrets");
    }

    #[test]
    fn report_renderers_scrub_planted_secrets_across_all_formats() {
        let fake_pat_owned = format!("dapi{}", "0123456789abcdef".repeat(2));
        let fake_pat = fake_pat_owned.as_str();
        let fake_dose = "doseabcdef0123456789abcdef01234567";
        let fake_ak = "AKIAIOSFODNN7EXAMPLE";
        let fake_sts = "IQoJb3JpZ2luX2VjFAKEEXAMPLETOKEN1234567890ABCD";
        let fake_jwt = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJ1c2VyIn0.signature123456";
        let fake_gcs = "ya29.a0AfB_byFakeGcsToken987654";
        let fake_amz_sig = "deadbeef0011223344556677";
        let fake_sas_sig = "SuperSecretSasSig999%3D";
        let fake_email = "alice.secret@databricks.com";
        let fake_host = "dbc-secret123.cloud.databricks.com";
        let safe_r2_loc = "r2://databricks-explorer@ef2cbe01cc130b45a59d76162d75145e.r2.cloudflarestorage.com/icegauge/table";

        let outcomes = vec![CheckOutcome {
            check_id: "cred.vended_credentials".into(),
            suite: CheckSuite::ViewsAndCredentials,
            engine: "pyiceberg".into(),
            engine_version: "0.12.0".into(),
            status: CheckStatus::Fail,
            p50_ms: 1.0,
            p95_ms: 1.5,
            http_status: Some(403),
            error_model: Some(json!({
                "config": {
                    "s3.access-key-id": fake_ak,
                    "s3.secret-access-key": "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
                    "s3.session-token": fake_sts,
                    "r2.secret-access-key": "r2SecretKeyExample987654321",
                },
                "access_token": fake_jwt,
                "owner_email": fake_email,
                "signed_url": format!("https://bucket.s3.amazonaws.com/f?X-Amz-Signature={fake_amz_sig}&sig={fake_sas_sig}"),
                "location": safe_r2_loc,
            })),
            stderr_excerpt: Some(format!(
                "Bearer {fake_pat} sp={fake_dose} gcs={fake_gcs} aws_secret_access_key=MyInlineAwsSecret123 owner={fake_email}"
            )),
            notes: Some(format!(
                "upstream https://{fake_host}/api/2.1/unity-catalog/iceberg-rest r2={safe_r2_loc}"
            )),
            evidence: Some(CheckEvidence {
                request: format!("GET https://{fake_host}/v1/catalogs/icegauge_r2/tables/orders_v2"),
                response_excerpt: Some(format!(
                    "Authorization: Bearer {fake_jwt} https://acct.blob.core.windows.net/c?sig={fake_sas_sig}"
                )),
                cassette_hint: None,
            }),
        }];
        let engines = summarize_engines(&[("pyiceberg".into(), "0.12.0".into(), true)], &outcomes);
        let report = ConformanceReport {
            schema_version: "1.0".into(),
            generated_at: "2026-12-13T12:00:00Z".into(),
            profile_name: "unity-catalog".into(),
            catalog_uri: format!("https://{fake_host}/api/2.1/unity-catalog/iceberg-rest"),
            warehouse: "icegauge_r2".into(),
            namespace: "icegauge_tck".into(),
            engines,
            outcomes,
        };

        let json_out = render_json_report(&report).unwrap();
        let md_out = render_markdown_report(&report);
        let html_out = render_html_report(&report);

        for (label, rendered) in [("json", &json_out), ("md", &md_out), ("html", &html_out)] {
            scrub::assert_no_secrets(rendered)
                .unwrap_or_else(|leaks| panic!("{label} leaked secrets: {leaks:?}"));
            for planted in [
                fake_pat,
                fake_dose,
                fake_ak,
                fake_sts,
                fake_jwt,
                fake_gcs,
                fake_amz_sig,
                fake_sas_sig,
                fake_email,
                fake_host,
                "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
                "r2SecretKeyExample987654321",
                "MyInlineAwsSecret123",
            ] {
                assert!(
                    !rendered.contains(planted),
                    "{label} unexpectedly contained planted secret `{planted}`"
                );
            }
            assert!(
                rendered.contains("r2://databricks-explorer@ef2cbe01cc130b45a59d76162d75145e.r2.cloudflarestorage.com"),
                "{label} must preserve R2 URI authority"
            );
        }
    }

    mod prop {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            #[test]
            fn malformed_profile_and_report_inputs_never_panic(raw in ".*") {
                let _ = toml::from_str::<CatalogProfile>(&raw);
                let _ = serde_json::from_str::<ConformanceReport>(&raw);

                let profile = CatalogProfile {
                    name: raw.clone(),
                    catalog_uri: raw.clone(),
                    warehouse: "wh".to_string(),
                    namespace: "ns".to_string(),
                    auth_mode: "none".to_string(),
                    vended_credentials: false,
                    enable_v3_checks: true,
                    enable_view_checks: true,
                    enable_abac_checks: true,
                    prefix: None,
                };
                let _ = profile.resolved_catalog_uri();
            }

            #[test]
            fn scrubber_and_renderers_never_panic_on_arbitrary_text(
                text in ".*",
                key in "[A-Za-z0-9_.-]{1,24}",
                host in "[a-z0-9-]{3,16}\\.cloud\\.databricks\\.com"
            ) {
                let _ = scrub::scrub_text(&text);
                let _ = scrub::assert_no_secrets(&text);

                let json_in = json!({
                    key: text,
                    "access_token": format!("dapi{}", "0123456789abcdef".repeat(2)),
                    "host_url": format!("https://{host}/api/2.1/unity-catalog/iceberg-rest")
                });
                let scrubbed_json = scrub::scrub_json(&json_in);
                assert!(!scrubbed_json.to_string().contains(&host));

                let outcomes = vec![CheckOutcome {
                    check_id: "disc.config".into(),
                    suite: CheckSuite::Discovery,
                    engine: "iceberg-rust".into(),
                    engine_version: "0.11.0".into(),
                    status: CheckStatus::Fail,
                    p50_ms: 1.0,
                    p95_ms: 2.0,
                    http_status: Some(500),
                    error_model: Some(json_in),
                    stderr_excerpt: Some(text.clone()),
                    notes: Some(text.clone()),
                    evidence: Some(CheckEvidence {
                        request: text.clone(),
                        response_excerpt: Some(text.clone()),
                        cassette_hint: None,
                    }),
                }];
                let report = ConformanceReport {
                    schema_version: "1.0".into(),
                    generated_at: "2026-12-13T00:00:00Z".into(),
                    profile_name: "prop".into(),
                    catalog_uri: format!("https://{host}"),
                    warehouse: "wh".into(),
                    namespace: "ns".into(),
                    engines: summarize_engines(&[("iceberg-rust".into(), "0.11.0".into(), true)], &outcomes),
                    outcomes,
                };
                let md = render_markdown_report(&report);
                let html = render_html_report(&report);
                let json_rendered = render_json_report(&report).expect("json renders");
                assert!(!md.contains(&host));
                assert!(!html.contains(&host));
                assert!(!json_rendered.contains(&host));
            }
        }
    }
}

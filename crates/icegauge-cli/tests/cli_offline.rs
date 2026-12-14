//! Offline CLI integration tests for `icegauge run`, `icegauge report`,
//! `icegauge capture`, `icegauge verify-cassettes`, and `icegauge checks`.

use icegauge_vcr::{start_replay_server, verify_cassette_dir};
use std::path::PathBuf;
use tempfile::TempDir;
use tokio::process::Command;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_run_report_and_capture_work_offline() {
    let root = workspace_root();
    let replay = start_replay_server(&root.join("cassettes/synthetic-uc"), "127.0.0.1:0")
        .await
        .expect("start replay server");

    let temp = TempDir::new().unwrap();
    let json_out = temp.path().join("results.json");
    let md_out = temp.path().join("matrix.md");
    let capture_dir = temp.path().join("captured");
    let capture_profile = temp.path().join("capture-profile.toml");

    let profile_toml = format!(
        r#"name = "offline-replay"
catalog_uri = "{}"
warehouse = "main"
namespace = "icegauge_tck"
auth_mode = "none"
vended_credentials = true
enable_v3_checks = true
enable_view_checks = true
enable_abac_checks = true
"#,
        replay.url()
    );
    std::fs::write(&capture_profile, profile_toml).unwrap();

    let bin = env!("CARGO_BIN_EXE_icegauge");

    // 1. `icegauge run`
    let run_status = Command::new(bin)
        .args([
            "run",
            "--profile",
            capture_profile.to_str().unwrap(),
            "--engines",
            "iceberg-rust,datafusion",
            "--iterations",
            "2",
            "--out",
            json_out.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute icegauge run");
    assert!(
        run_status.status.success(),
        "icegauge run failed: {}",
        String::from_utf8_lossy(&run_status.stderr)
    );
    assert!(json_out.exists());

    // 2. `icegauge run --suite v3-uc`
    let suite_run = Command::new(bin)
        .args([
            "run",
            "--profile",
            capture_profile.to_str().unwrap(),
            "--engines",
            "iceberg-rust",
            "--suite",
            "v3-uc",
            "--iterations",
            "1",
            "--format",
            "json",
        ])
        .output()
        .await
        .expect("execute icegauge run --suite v3-uc");
    assert!(suite_run.status.success());
    let suite_json: serde_json::Value = serde_json::from_slice(&suite_run.stdout).unwrap();
    assert_eq!(suite_json["outcomes"].as_array().unwrap().len(), 5);

    // 3. `icegauge report --format markdown`
    let report_out = Command::new(bin)
        .args([
            "report",
            "--input",
            json_out.to_str().unwrap(),
            "--format",
            "markdown",
            "--out",
            md_out.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute icegauge report");
    assert!(
        report_out.status.success(),
        "icegauge report failed: {}",
        String::from_utf8_lossy(&report_out.stderr)
    );
    let md = std::fs::read_to_string(&md_out).unwrap();
    assert!(md.contains("# icegauge Compatibility Matrix"));
    assert!(md.contains("CommitFailedException"));
    assert!(md.contains("ForbiddenException"));

    // 3b. `icegauge report --format html`
    let html_out = temp.path().join("matrix.html");
    let html_status = Command::new(bin)
        .args([
            "report",
            "--input",
            json_out.to_str().unwrap(),
            "--format",
            "html",
            "--out",
            html_out.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute icegauge report --format html");
    assert!(
        html_status.status.success(),
        "icegauge report html failed: {}",
        String::from_utf8_lossy(&html_status.stderr)
    );
    let html = std::fs::read_to_string(&html_out).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("CommitFailedException"));
    assert!(html.contains("ForbiddenException"));

    // 3c. `icegauge preflight` succeeds against offline replay server
    let preflight_out = Command::new(bin)
        .args([
            "preflight",
            "--profile",
            capture_profile.to_str().unwrap(),
            "--engines",
            "iceberg-rust,datafusion",
        ])
        .output()
        .await
        .expect("execute icegauge preflight");
    assert!(
        preflight_out.status.success(),
        "icegauge preflight failed: {}\nstdout: {}",
        String::from_utf8_lossy(&preflight_out.stderr),
        String::from_utf8_lossy(&preflight_out.stdout)
    );
    let preflight_stdout = String::from_utf8_lossy(&preflight_out.stdout);
    assert!(preflight_stdout.contains("prefix `main`"));
    assert!(preflight_stdout.contains("fixture.orders_v2"));

    // 4. `icegauge capture` through ephemeral record proxy -> replay server
    let cap_json_out = temp.path().join("cap-results.json");
    let cap_md_out = temp.path().join("cap-matrix.md");
    let cap_html_out = temp.path().join("cap-matrix.html");
    let capture_out = Command::new(bin)
        .args([
            "capture",
            "--profile",
            capture_profile.to_str().unwrap(),
            "--engines",
            "iceberg-rust",
            "--iterations",
            "1",
            "--out",
            capture_dir.to_str().unwrap(),
            "--results-out",
            cap_json_out.to_str().unwrap(),
            "--markdown-out",
            cap_md_out.to_str().unwrap(),
            "--html-out",
            cap_html_out.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute icegauge capture");
    assert!(
        capture_out.status.success(),
        "icegauge capture failed: {}",
        String::from_utf8_lossy(&capture_out.stderr)
    );
    assert!(verify_cassette_dir(&capture_dir).unwrap() > 0);
    let cap_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&cap_json_out).unwrap()).unwrap();
    assert!(!cap_json["outcomes"].as_array().unwrap().is_empty());
    assert!(std::fs::read_to_string(&cap_md_out)
        .unwrap()
        .contains("# icegauge Compatibility Matrix"));
    assert!(std::fs::read_to_string(&cap_html_out)
        .unwrap()
        .starts_with("<!DOCTYPE html>"));

    // 5. `icegauge verify-cassettes` succeeds on synthetic-uc and fails on leaked secrets
    let verify_ok = Command::new(bin)
        .args([
            "verify-cassettes",
            "--cassettes",
            root.join("cassettes/synthetic-uc").to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute verify-cassettes");
    assert!(verify_ok.status.success());

    let leaky_dir = temp.path().join("leaky");
    std::fs::create_dir_all(&leaky_dir).unwrap();
    std::fs::write(
        leaky_dir.join("01_leak.json"),
        r#"{"id":"leak","method":"GET","path":"/v1/config","status":200,"response_body":{"host":"https://dbc-1234.cloud.databricks.com"}}"#,
    )
    .unwrap();
    let verify_fail = Command::new(bin)
        .args([
            "verify-cassettes",
            "--cassettes",
            leaky_dir.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute verify-cassettes on leak");
    assert!(!verify_fail.status.success());

    // 5b. `icegauge verify-outputs` passes on generated reports and rejects leaked markdown/html
    let verify_out_ok = Command::new(bin)
        .args([
            "verify-outputs",
            "--path",
            cap_json_out.to_str().unwrap(),
            "--path",
            cap_md_out.to_str().unwrap(),
            "--path",
            cap_html_out.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute verify-outputs");
    assert!(
        verify_out_ok.status.success(),
        "verify-outputs failed: {}",
        String::from_utf8_lossy(&verify_out_ok.stderr)
    );

    let leaky_report = temp.path().join("leaky-report.md");
    std::fs::write(&leaky_report, "leak AWS key AKIAIOSFODNN7EXAMPLE").unwrap();
    let verify_out_fail = Command::new(bin)
        .args(["verify-outputs", "--path", leaky_report.to_str().unwrap()])
        .output()
        .await
        .expect("execute verify-outputs on leak");
    assert!(!verify_out_fail.status.success());

    // 6. `icegauge checks --format json`
    let checks_out = Command::new(bin)
        .args(["checks", "--format", "json"])
        .output()
        .await
        .expect("execute icegauge checks");
    assert!(checks_out.status.success());
    let checks_json: serde_json::Value = serde_json::from_slice(&checks_out.stdout).unwrap();
    assert_eq!(checks_json.as_array().unwrap().len(), 17);

    // 7. `--fail-on-error` exits 0 when suite passes and 2 when ABAC fails
    let fail_on_ok = Command::new(bin)
        .args([
            "run",
            "--profile",
            capture_profile.to_str().unwrap(),
            "--engines",
            "iceberg-rust",
            "--suite",
            "v2-core",
            "--iterations",
            "1",
            "--fail-on-error",
        ])
        .output()
        .await
        .expect("execute v2-core with --fail-on-error");
    assert_eq!(fail_on_ok.status.code(), Some(0));

    let fail_on_abac = Command::new(bin)
        .args([
            "run",
            "--profile",
            capture_profile.to_str().unwrap(),
            "--engines",
            "iceberg-rust",
            "--suite",
            "concurrency-abac",
            "--iterations",
            "1",
            "--fail-on-error",
        ])
        .output()
        .await
        .expect("execute concurrency-abac with --fail-on-error");
    assert_eq!(fail_on_abac.status.code(), Some(2));

    // 8. `icegauge report --format junit` and `--format badge`
    let junit_out = temp.path().join("results.junit.xml");
    let junit_status = Command::new(bin)
        .args([
            "report",
            "--input",
            json_out.to_str().unwrap(),
            "--format",
            "junit",
            "--out",
            junit_out.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute report junit");
    assert!(junit_status.status.success());
    let junit_str = std::fs::read_to_string(&junit_out).unwrap();
    assert!(junit_str.contains("<testsuites"));

    let badge_out = temp.path().join("badge.svg");
    let badge_status = Command::new(bin)
        .args([
            "report",
            "--input",
            json_out.to_str().unwrap(),
            "--format",
            "badge",
            "--out",
            badge_out.to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute report badge");
    assert!(badge_status.status.success());
    let badge_str = std::fs::read_to_string(&badge_out).unwrap();
    assert!(badge_str.contains("<svg"));

    // 9. `icegauge diff`
    let diff_html_out = temp.path().join("diff.html");
    let diff_status = Command::new(bin)
        .args([
            "diff",
            "--baseline",
            json_out.to_str().unwrap(),
            "--candidate",
            json_out.to_str().unwrap(),
            "--format",
            "html",
            "--out",
            diff_html_out.to_str().unwrap(),
            "--fail-on-regression",
        ])
        .output()
        .await
        .expect("execute icegauge diff");
    assert_eq!(diff_status.status.code(), Some(0));
    assert!(std::fs::read_to_string(&diff_html_out)
        .unwrap()
        .contains("icegauge Conformance Diff"));

    // 10. `icegauge init` (verify all embedded templates match `profiles/*.toml` verbatim) & `icegauge doctor`
    for (tpl, filename) in [
        ("unity-catalog", "unity-catalog.toml"),
        ("lakekeeper", "lakekeeper.toml"),
        ("polaris", "local-polaris.toml"),
        ("aws-s3-tables", "aws-s3-tables.toml"),
        ("nessie", "nessie.toml"),
        ("gravitino", "gravitino.toml"),
    ] {
        let init_out = temp.path().join(filename);
        let init_status = Command::new(bin)
            .args([
                "init",
                "--template",
                tpl,
                "--out",
                init_out.to_str().unwrap(),
            ])
            .output()
            .await
            .expect("execute icegauge init");
        assert!(init_status.status.success(), "init failed for {tpl}");
        let expected = std::fs::read_to_string(root.join("profiles").join(filename)).unwrap();
        let actual = std::fs::read_to_string(&init_out).unwrap();
        assert_eq!(actual, expected, "template drift for {filename}");
    }

    let doctor_status = Command::new(bin)
        .args([
            "doctor",
            "--cassettes",
            root.join("cassettes").to_str().unwrap(),
        ])
        .output()
        .await
        .expect("execute icegauge doctor");
    assert_eq!(doctor_status.status.code(), Some(0));

    replay.shutdown().await;
}

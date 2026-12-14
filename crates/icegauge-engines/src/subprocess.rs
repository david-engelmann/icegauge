//! Subprocess drivers for DuckDB and PyIceberg (`python/icegauge_pyiceberg/runner.py`).

use crate::common::bearer_token_from_env;
use crate::rest_probe::RestProbe;
use crate::{EngineAvailability, EngineDriver, EngineRunConfig};
use async_trait::async_trait;
use icegauge_spec::{CatalogProfile, CheckOutcome, CheckSpec, CheckStatus};
use serde::Deserialize;
use std::path::PathBuf;
use tokio::process::Command;

#[derive(Debug, Deserialize)]
struct ProbePayload {
    available: bool,
    version: String,
    reason: Option<String>,
}

/// Subprocess conformance driver for PyIceberg (`python/icegauge_pyiceberg/runner.py`).
#[derive(Debug, Default)]
pub struct PyIcebergDriver;

/// Subprocess conformance driver for DuckDB Iceberg extension (`duckdb` CLI / Python `duckdb`).
#[derive(Debug, Default)]
pub struct DuckDbDriver;

#[async_trait]
impl EngineDriver for PyIcebergDriver {
    fn id(&self) -> &'static str {
        "pyiceberg"
    }

    async fn probe(&self) -> EngineAvailability {
        probe_python_runner("pyiceberg").await
    }

    async fn run_checks(
        &self,
        profile: &CatalogProfile,
        catalog_uri: &str,
        checks: &[CheckSpec],
        config: &EngineRunConfig,
    ) -> Vec<CheckOutcome> {
        run_python_runner(self.id(), profile, catalog_uri, checks, config).await
    }
}

#[async_trait]
impl EngineDriver for DuckDbDriver {
    fn id(&self) -> &'static str {
        "duckdb"
    }

    async fn probe(&self) -> EngineAvailability {
        // Prefer probing via runner.py (which checks Python `duckdb`), falling back to `duckdb` CLI.
        let py_probe = probe_python_runner("duckdb").await;
        if py_probe.available {
            return py_probe;
        }
        if let Ok(output) = Command::new("duckdb").arg("--version").output().await {
            if output.status.success() {
                let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return EngineAvailability {
                    engine: "duckdb".to_string(),
                    version: if ver.is_empty() {
                        "cli".to_string()
                    } else {
                        ver
                    },
                    available: false,
                    reason: Some(
                        "duckdb CLI found, but Python `duckdb` package required by runner.py is missing"
                            .to_string(),
                    ),
                };
            }
        }
        py_probe
    }

    async fn run_checks(
        &self,
        profile: &CatalogProfile,
        catalog_uri: &str,
        checks: &[CheckSpec],
        config: &EngineRunConfig,
    ) -> Vec<CheckOutcome> {
        run_python_runner(self.id(), profile, catalog_uri, checks, config).await
    }
}

fn find_python_binary() -> PathBuf {
    if let Ok(custom) = std::env::var("ICEGAUGE_PYTHON") {
        let p = PathBuf::from(&custom);
        if p.exists() {
            return p;
        }
    }

    let cwd_venv = PathBuf::from(".venv/bin/python");
    if cwd_venv.exists() {
        return cwd_venv;
    }

    let manifest_venv = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.venv/bin/python");
    if manifest_venv.exists() {
        return manifest_venv;
    }

    PathBuf::from("python3")
}

fn find_runner_script() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("ICEGAUGE_PYTHON_RUNNER") {
        let p = PathBuf::from(custom);
        if p.exists() {
            return Some(p);
        }
    }

    let cwd_rel = PathBuf::from("python/icegauge_pyiceberg/runner.py");
    if cwd_rel.exists() {
        return Some(cwd_rel);
    }

    let manifest_rel =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../python/icegauge_pyiceberg/runner.py");
    if manifest_rel.exists() {
        return Some(manifest_rel);
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for ancestor in dir.ancestors().take(4) {
                let candidate = ancestor.join("python/icegauge_pyiceberg/runner.py");
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

async fn probe_python_runner(engine: &str) -> EngineAvailability {
    let Some(script) = find_runner_script() else {
        return EngineAvailability {
            engine: engine.to_string(),
            version: "unavailable".to_string(),
            available: false,
            reason: Some("python/icegauge_pyiceberg/runner.py not found".to_string()),
        };
    };

    let python = find_python_binary();
    let output = Command::new(&python)
        .arg(&script)
        .arg("--probe")
        .arg("--engine")
        .arg(engine)
        .output()
        .await;

    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            match serde_json::from_str::<ProbePayload>(stdout.trim()) {
                Ok(parsed) => EngineAvailability {
                    engine: engine.to_string(),
                    version: parsed.version,
                    available: parsed.available,
                    reason: parsed.reason,
                },
                Err(e) => EngineAvailability {
                    engine: engine.to_string(),
                    version: "unavailable".to_string(),
                    available: false,
                    reason: Some(format!("invalid probe JSON from runner.py: {e}")),
                },
            }
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            EngineAvailability {
                engine: engine.to_string(),
                version: "unavailable".to_string(),
                available: false,
                reason: Some(if stderr.is_empty() {
                    format!("python3 --probe exited with {}", out.status)
                } else {
                    stderr
                }),
            }
        }
        Err(err) => EngineAvailability {
            engine: engine.to_string(),
            version: "unavailable".to_string(),
            available: false,
            reason: Some(format!("failed to invoke python3: {err}")),
        },
    }
}

async fn run_python_runner(
    engine: &str,
    profile: &CatalogProfile,
    catalog_uri: &str,
    checks: &[CheckSpec],
    config: &EngineRunConfig,
) -> Vec<CheckOutcome> {
    let availability = probe_python_runner(engine).await;
    if !availability.available {
        let reason = availability
            .reason
            .unwrap_or_else(|| format!("{engine} binary/package unavailable"));
        return skipped_outcomes(engine, &availability.version, checks, &reason);
    }

    let Some(script) = find_runner_script() else {
        return skipped_outcomes(
            engine,
            "unavailable",
            checks,
            "python/icegauge_pyiceberg/runner.py not found",
        );
    };

    let check_ids = checks.iter().map(|c| c.id).collect::<Vec<_>>().join(",");
    let probe = RestProbe::new(catalog_uri).with_bearer_token(bearer_token_from_env(profile));
    let prefix = probe
        .discover_prefix(&profile.warehouse, profile.effective_prefix())
        .await;
    let python = find_python_binary();

    let mut cmd = Command::new(&python);
    cmd.arg(&script)
        .arg("--engine")
        .arg(engine)
        .arg("--catalog-uri")
        .arg(catalog_uri)
        .arg("--warehouse")
        .arg(&profile.warehouse)
        .arg("--namespace")
        .arg(&profile.namespace)
        .arg("--prefix")
        .arg(&prefix)
        .arg("--checks")
        .arg(&check_ids)
        .arg("--iterations")
        .arg(config.iterations.max(1).to_string());
    if profile.vended_credentials {
        cmd.arg("--vended-credentials");
    }

    match cmd.output().await {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            match serde_json::from_str::<Vec<CheckOutcome>>(stdout.trim()) {
                Ok(parsed) => parsed
                    .iter()
                    .map(icegauge_spec::scrub::scrub_outcome)
                    .collect(),
                Err(e) => skipped_outcomes(
                    engine,
                    &availability.version,
                    checks,
                    &format!("failed to parse runner.py JSON output: {e}"),
                ),
            }
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            skipped_outcomes(
                engine,
                &availability.version,
                checks,
                &format!("runner.py failed ({}): {stderr}", out.status),
            )
        }
        Err(err) => skipped_outcomes(
            engine,
            &availability.version,
            checks,
            &format!("failed to execute runner.py: {err}"),
        ),
    }
}

fn skipped_outcomes(
    engine: &str,
    version: &str,
    checks: &[CheckSpec],
    reason: &str,
) -> Vec<CheckOutcome> {
    checks
        .iter()
        .map(|spec| CheckOutcome {
            check_id: spec.id.to_string(),
            suite: spec.suite,
            engine: engine.to_string(),
            engine_version: version.to_string(),
            status: CheckStatus::Skipped,
            p50_ms: 0.0,
            p95_ms: 0.0,
            http_status: None,
            error_model: None,
            stderr_excerpt: Some(reason.to_string()),
            notes: Some("optional external engine unavailable in environment".to_string()),
            evidence: None,
        })
        .collect()
}

//! `icegauge` CLI for multi-engine Iceberg REST conformance testing, VCR recording,
//! deterministic offline replay, and compatibility matrix generation.

use clap::{Parser, Subcommand};
use icegauge_engines::common::bearer_token_from_env;
use icegauge_engines::rest_probe::RestProbe;
use icegauge_engines::{driver_for, run_suite, EngineError, EngineKind, EngineRunConfig};
use icegauge_spec::scrub::{assert_no_secrets, verify_path_no_secrets};
use icegauge_spec::{
    all_checks, checks_for_profile, diff_reports, render_badge_svg, render_diff_html,
    render_diff_json, render_diff_markdown, render_html_report, render_json_report,
    render_junit_report, render_markdown_report, CatalogProfile, CheckStatus, CheckSuite,
    ConformanceReport, ReportDiff, SpecError,
};
use icegauge_vcr::{start_record_proxy, start_replay_server, verify_cassette_dir, VcrError};
use serde_json::Value;
use std::path::{Path, PathBuf};
use thiserror::Error;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Error)]
enum CliError {
    #[error(transparent)]
    Spec(#[from] SpecError),
    #[error(transparent)]
    Engine(#[from] EngineError),
    #[error(transparent)]
    Vcr(#[from] VcrError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "invalid report format `{0}` (expected `markdown`, `json`, `html`, `junit`, or `badge`)"
    )]
    InvalidFormat(String),
    #[error("invalid diff format `{0}` (expected `markdown`, `json`, or `html`)")]
    InvalidDiffFormat(String),
    #[error("unknown profile template `{0}` (expected `unity-catalog`, `lakekeeper`, `polaris`, `aws-s3-tables`, `nessie`, or `gravitino`)")]
    InvalidTemplate(String),
    #[error("output file `{}` already exists (pass `--force` to overwrite)", .0.display())]
    AlreadyExists(PathBuf),
    #[error("secret leak check failed: {}", .0.join("; "))]
    SecretLeak(Vec<String>),
}

#[derive(Parser)]
#[command(
    name = "icegauge",
    version,
    about = "Multi-engine Iceberg REST conformance suite, compatibility matrix generator & VCR server"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Execute conformance checks against a catalog profile.
    Run {
        #[arg(long, help = "Path to a TOML catalog profile")]
        profile: PathBuf,
        #[arg(
            long,
            default_value = "iceberg-rust,datafusion",
            help = "Comma-separated engines (iceberg-rust,datafusion,duckdb,pyiceberg)"
        )]
        engines: String,
        #[arg(long, help = "Write rendered report to file instead of stdout")]
        out: Option<PathBuf>,
        #[arg(
            long,
            default_value_t = 3,
            help = "Timed iterations per check for p50/p95"
        )]
        iterations: usize,
        #[arg(long, help = "Override profile catalog_uri")]
        catalog_uri: Option<String>,
        #[arg(
            long,
            default_value = "json",
            help = "Output format: json, markdown, html, junit, or badge"
        )]
        format: String,
        #[arg(long, help = "Filter to a single suite slug (e.g. v3-uc)")]
        suite: Option<String>,
        #[arg(long, help = "Comma-separated check IDs to execute")]
        check: Option<String>,
        #[arg(long, help = "Exit with code 2 if any executed check fails")]
        fail_on_error: bool,
    },
    /// Run a transparent token-scrubbing HTTP recording proxy in front of an upstream catalog.
    Record {
        #[arg(long, help = "Upstream Iceberg REST catalog base URL to proxy")]
        upstream: String,
        #[arg(
            long,
            default_value = "127.0.0.1:8181",
            help = "Local host:port bind address for the proxy server"
        )]
        listen: String,
        #[arg(long, help = "Directory to write scrubbed JSON cassette files into")]
        out: PathBuf,
    },
    /// Run a deterministic offline Iceberg REST replay server from scrubbed cassettes.
    Replay {
        #[arg(long, help = "Directory containing scrubbed JSON cassette files")]
        cassettes: PathBuf,
        #[arg(
            long,
            default_value = "127.0.0.1:8181",
            help = "Local host:port bind address for the replay server"
        )]
        listen: String,
        #[arg(
            long,
            help = "Write scrubbed JSON cassette hit/miss coverage summary on shutdown"
        )]
        coverage_out: Option<PathBuf>,
    },
    /// Render a JSON results file as Markdown, HTML, JUnit XML, SVG badge, or JSON.
    Report {
        #[arg(long, help = "Path to JSON results produced by `icegauge run`")]
        input: PathBuf,
        #[arg(
            long,
            default_value = "markdown",
            help = "Output format: markdown, html, json, junit, or badge"
        )]
        format: String,
        #[arg(long, help = "Write rendered report to file instead of stdout")]
        out: Option<PathBuf>,
    },
    /// Compare two JSON conformance reports and highlight regressions, fixes, and latency deltas.
    Diff {
        #[arg(
            long,
            help = "Path to the baseline JSON report produced by `icegauge run`"
        )]
        baseline: PathBuf,
        #[arg(
            long,
            help = "Path to the candidate JSON report produced by `icegauge run`"
        )]
        candidate: PathBuf,
        #[arg(
            long,
            default_value = "markdown",
            help = "Output format: markdown, html, or json"
        )]
        format: String,
        #[arg(long, help = "Write rendered diff report to file instead of stdout")]
        out: Option<PathBuf>,
        #[arg(
            long,
            help = "Exit with code 2 if any PASS check regressed to FAIL or UNSUPPORTED"
        )]
        fail_on_regression: bool,
    },
    /// Diagnose local CLI, Rust/Python/DuckDB engine drivers, and committed cassette health offline.
    Doctor {
        #[arg(
            long,
            default_value = "cassettes",
            help = "Optional cassettes root directory to verify for secret leaks"
        )]
        cassettes: PathBuf,
    },
    /// Scaffold a clean TOML catalog profile template with zero embedded secrets.
    Init {
        #[arg(
            long,
            default_value = "unity-catalog",
            help = "Template: unity-catalog, lakekeeper, polaris, aws-s3-tables, nessie, or gravitino"
        )]
        template: String,
        #[arg(long, help = "Destination path to write the TOML profile")]
        out: PathBuf,
        #[arg(long, help = "Overwrite destination file if it already exists")]
        force: bool,
    },
    /// Verify environment variables, REST endpoint, seed tables, and local engine runtimes before live capture.
    Preflight {
        #[arg(long, help = "Path to a TOML catalog profile")]
        profile: PathBuf,
        #[arg(
            long,
            default_value = "iceberg-rust,datafusion,duckdb,pyiceberg",
            help = "Comma-separated engines to probe"
        )]
        engines: String,
        #[arg(long, help = "Override profile catalog_uri")]
        catalog_uri: Option<String>,
    },
    /// Capture scrubbed cassettes by running the conformance suite through an ephemeral record proxy.
    Capture {
        #[arg(long, help = "Path to a TOML catalog profile")]
        profile: PathBuf,
        #[arg(long, help = "Directory to write scrubbed JSON cassette files into")]
        out: PathBuf,
        #[arg(
            long,
            default_value = "iceberg-rust,datafusion,duckdb,pyiceberg",
            help = "Comma-separated engines to run through the recording proxy"
        )]
        engines: String,
        #[arg(
            long,
            default_value_t = 1,
            help = "Timed iterations per check for p50/p95"
        )]
        iterations: usize,
        #[arg(long, help = "Also write raw JSON ConformanceReport to file")]
        results_out: Option<PathBuf>,
        #[arg(long, help = "Also write Markdown compatibility matrix to file")]
        markdown_out: Option<PathBuf>,
        #[arg(
            long,
            help = "Also write self-contained HTML compatibility matrix to file"
        )]
        html_out: Option<PathBuf>,
    },
    /// Verify that every cassette in a directory is valid JSON with zero leaked secrets.
    VerifyCassettes {
        #[arg(long, help = "Directory containing JSON cassette files to verify")]
        cassettes: PathBuf,
    },
    /// Scan reports, cassettes, and generated files (.json/.md/.html/.txt/.toml/.log) for leaked secrets.
    VerifyOutputs {
        #[arg(
            long = "path",
            required = true,
            value_name = "PATH",
            help = "File or directory path to scan (repeatable)"
        )]
        paths: Vec<PathBuf>,
    },
    /// List conformance checks defined in the `icegauge` registry.
    Checks {
        #[arg(
            long,
            help = "Optional TOML profile to filter enabled checks (v3, views, abac)"
        )]
        profile: Option<PathBuf>,
        #[arg(long, default_value = "table", help = "Output format: table or json")]
        format: String,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .init();

    match run_cli().await {
        Ok(exit_code) => {
            if exit_code != 0 {
                std::process::exit(exit_code);
            }
        }
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}

async fn run_cli() -> Result<i32, CliError> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Run {
            profile,
            engines,
            out,
            iterations,
            catalog_uri,
            format,
            suite,
            check,
            fail_on_error,
        } => {
            let mut prof = CatalogProfile::from_file(&profile)?;
            if let Some(uri) = catalog_uri {
                prof = prof.with_catalog_uri(uri);
            }
            let engine_list = EngineKind::parse_csv(&engines)?;
            let suite_filter = suite.as_deref().map(str::parse::<CheckSuite>).transpose()?;
            let check_filter = check.map(|csv| {
                csv.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            });
            let report = run_suite(
                &prof,
                &engine_list,
                &EngineRunConfig {
                    iterations,
                    suite_filter,
                    check_filter,
                },
            )
            .await?;
            let rendered = format_report(&report, &format)?;
            if let Some(out_path) = out {
                write_output_file(&out_path, &rendered)?;
                println!("wrote conformance report to {}", out_path.display());
            } else {
                println!("{rendered}");
            }
            if fail_on_error
                && report
                    .outcomes
                    .iter()
                    .any(|o| o.status == CheckStatus::Fail)
            {
                return Ok(2);
            }
        }
        Commands::Record {
            upstream,
            listen,
            out,
        } => {
            let handle = start_record_proxy(&upstream, &listen, &out).await?;
            println!(
                "icegauge record proxy listening on {} -> {} (writing scrubbed cassettes to {})",
                handle.url(),
                upstream,
                out.display()
            );
            tokio::signal::ctrl_c().await?;
            let count = handle.recorded_count();
            handle.shutdown().await;
            println!("recorded {count} scrubbed cassette(s)");
        }
        Commands::Replay {
            cassettes,
            listen,
            coverage_out,
        } => {
            let handle = start_replay_server(&cassettes, &listen).await?;
            println!(
                "icegauge replay server listening on {} ({} cassettes from {})",
                handle.url(),
                handle.cassette_count(),
                cassettes.display()
            );
            tokio::signal::ctrl_c().await?;
            let snapshot = handle.coverage_snapshot();
            handle.shutdown().await;
            if let Some(path) = coverage_out {
                let serialized = serde_json::to_string_pretty(&snapshot)?;
                write_output_file(&path, &serialized)?;
                println!("wrote scrubbed replay coverage to {}", path.display());
            }
        }
        Commands::Report { input, format, out } => {
            let raw = std::fs::read_to_string(&input)?;
            let report: ConformanceReport = serde_json::from_str(&raw)?;
            let rendered = format_report(&report, &format)?;
            if let Some(out_path) = out {
                write_output_file(&out_path, &rendered)?;
                println!("wrote {} report to {}", format, out_path.display());
            } else {
                println!("{rendered}");
            }
        }
        Commands::Diff {
            baseline,
            candidate,
            format,
            out,
            fail_on_regression,
        } => {
            let base_raw = std::fs::read_to_string(&baseline)?;
            let cand_raw = std::fs::read_to_string(&candidate)?;
            let base_report: ConformanceReport = serde_json::from_str(&base_raw)?;
            let cand_report: ConformanceReport = serde_json::from_str(&cand_raw)?;
            let diff = diff_reports(&base_report, &cand_report);
            let rendered = format_diff(&diff, &format)?;
            if let Some(out_path) = out {
                write_output_file(&out_path, &rendered)?;
                println!("wrote {} diff report to {}", format, out_path.display());
            } else {
                println!("{rendered}");
            }
            if fail_on_regression && diff.summary.regressions > 0 {
                return Ok(2);
            }
        }
        Commands::Doctor { cassettes } => {
            return run_doctor(&cassettes).await;
        }
        Commands::Init {
            template,
            out,
            force,
        } => {
            if out.exists() && !force {
                return Err(CliError::AlreadyExists(out));
            }
            let content = profile_template(&template)?;
            write_output_file(&out, content)?;
            println!("wrote `{template}` profile template to {}", out.display());
        }
        Commands::Preflight {
            profile,
            engines,
            catalog_uri,
        } => {
            return run_preflight(&profile, &engines, catalog_uri).await;
        }
        Commands::Capture {
            profile,
            out,
            engines,
            iterations,
            results_out,
            markdown_out,
            html_out,
        } => {
            let prof = CatalogProfile::from_file(&profile)?;
            let upstream = prof.resolved_catalog_uri()?;
            let engine_list = EngineKind::parse_csv(&engines)?;
            let proxy = start_record_proxy(&upstream, "127.0.0.1:0", &out).await?;
            let proxied_prof = prof.with_catalog_uri(proxy.url());
            let mut report = run_suite(
                &proxied_prof,
                &engine_list,
                &EngineRunConfig {
                    iterations,
                    ..Default::default()
                },
            )
            .await?;
            report.catalog_uri = icegauge_spec::scrub::scrub_text(&upstream);
            let count = proxy.recorded_count();
            proxy.shutdown().await;
            let verified = verify_cassette_dir(&out)?;
            if let Some(path) = results_out {
                let json = render_json_report(&report)?;
                write_output_file(&path, &json)?;
                println!("wrote JSON report to {}", path.display());
            }
            if let Some(path) = markdown_out {
                let md = render_markdown_report(&report);
                write_output_file(&path, &md)?;
                println!("wrote Markdown matrix to {}", path.display());
            }
            if let Some(path) = html_out {
                let html = render_html_report(&report);
                write_output_file(&path, &html)?;
                println!("wrote HTML matrix to {}", path.display());
            }
            println!(
                "captured {count} scrubbed cassette(s) ({verified} verified) into {} ({} outcome(s) recorded)",
                out.display(),
                report.outcomes.len()
            );
        }
        Commands::VerifyCassettes { cassettes } => {
            let count = verify_cassette_dir(&cassettes)?;
            println!(
                "verified {count} cassette(s) in {} (zero leaked secrets)",
                cassettes.display()
            );
        }
        Commands::VerifyOutputs { paths } => {
            let mut total = 0usize;
            let mut all_leaks = Vec::new();
            for path in &paths {
                match verify_path_no_secrets(path) {
                    Ok(count) => {
                        total += count;
                        println!(
                            "verified {count} output file(s) in {} (zero leaked secrets)",
                            path.display()
                        );
                    }
                    Err(mut leaks) => all_leaks.append(&mut leaks),
                }
            }
            if !all_leaks.is_empty() {
                return Err(CliError::SecretLeak(all_leaks));
            }
            println!("verified {total} total file(s) with zero leaked secrets");
        }
        Commands::Checks { profile, format } => {
            let checks = match profile {
                Some(path) => checks_for_profile(&CatalogProfile::from_file(&path)?),
                None => all_checks(),
            };
            if format.eq_ignore_ascii_case("json") {
                println!("{}", serde_json::to_string_pretty(&checks)?);
            } else {
                println!("{:<18} {:<36} TITLE", "SUITE", "CHECK ID");
                for c in checks {
                    println!("{:<18} {:<36} {}", c.suite.slug(), c.id, c.title);
                }
            }
        }
    }
    Ok(0)
}

fn write_output_file(path: &Path, contents: &str) -> Result<(), CliError> {
    if let Err(leaks) = assert_no_secrets(contents) {
        return Err(CliError::SecretLeak(
            leaks
                .into_iter()
                .map(|leak| format!("{}: {leak}", path.display()))
                .collect(),
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, contents)?;
    Ok(())
}

async fn run_preflight(
    profile_path: &Path,
    engines_csv: &str,
    catalog_uri_override: Option<String>,
) -> Result<i32, CliError> {
    let mut prof = CatalogProfile::from_file(profile_path)?;
    if let Some(uri) = catalog_uri_override {
        prof = prof.with_catalog_uri(uri);
    }
    let catalog_uri = prof.resolved_catalog_uri()?;
    let engine_list = EngineKind::parse_csv(engines_csv)?;

    println!(
        "icegauge preflight — profile `{}` (warehouse `{}`, namespace `{}`)",
        prof.name, prof.warehouse, prof.namespace
    );
    println!("[OK]   {:<26} {}", "catalog_uri", catalog_uri);

    let mut failed = false;

    // 1. Auth check (never log credential values)
    let token = bearer_token_from_env(&prof);
    if prof.auth_mode.eq_ignore_ascii_case("none") {
        println!("[OK]   {:<26} auth_mode=none", "auth");
    } else {
        let has_oauth = std::env::var("DATABRICKS_CLIENT_ID").is_ok_and(|v| !v.is_empty())
            && std::env::var("DATABRICKS_CLIENT_SECRET").is_ok_and(|v| !v.is_empty());
        match (token.is_some(), has_oauth) {
            (true, true) => println!(
                "[OK]   {:<26} bearer token and OAuth M2M env vars present",
                "auth"
            ),
            (true, false) => println!("[OK]   {:<26} bearer token env var present", "auth"),
            (false, true) => println!(
                "[OK]   {:<26} DATABRICKS_CLIENT_ID/SECRET env vars present",
                "auth"
            ),
            (false, false) => {
                failed = true;
                println!(
                    "[FAIL] {:<26} set ICEGAUGE_TOKEN/DATABRICKS_TOKEN or DATABRICKS_CLIENT_ID+DATABRICKS_CLIENT_SECRET",
                    "auth"
                );
            }
        }
    }

    // 2. Config & prefix discovery
    let probe = RestProbe::new(&catalog_uri).with_bearer_token(token);
    let cfg_res = probe
        .get_json(&format!("/v1/config?warehouse={}", prof.warehouse), &[])
        .await;
    let discovered_prefix = cfg_res
        .body
        .as_ref()
        .and_then(|b| {
            b.pointer("/overrides/prefix")
                .or_else(|| b.pointer("/defaults/prefix"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| prof.effective_prefix().to_string());

    if cfg_res.is_success() {
        println!(
            "[OK]   {:<26} HTTP {} (prefix `{}`)",
            "rest.config",
            cfg_res.status.unwrap_or(200),
            discovered_prefix
        );
    } else {
        failed = true;
        println!(
            "[FAIL] {:<26} {}",
            "rest.config",
            cfg_res
                .failure_excerpt()
                .unwrap_or_else(|| "GET /v1/config failed".to_string())
        );
    }

    // 3. Namespace presence check
    let ns_res = probe
        .get_json(&format!("/v1/{discovered_prefix}/namespaces"), &[])
        .await;
    let ns_found = ns_res
        .body
        .as_ref()
        .and_then(|b| b.get("namespaces"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter().any(|entry| {
                entry.as_array().is_some_and(|parts| {
                    parts.len() == 1 && parts[0].as_str() == Some(prof.namespace.as_str())
                }) || entry.as_str() == Some(prof.namespace.as_str())
            })
        });
    if ns_res.is_success() && ns_found {
        println!(
            "[OK]   {:<26} HTTP {} (`{}` visible)",
            "rest.namespace",
            ns_res.status.unwrap_or(200),
            prof.namespace
        );
    } else if ns_res.is_success() {
        failed = true;
        println!(
            "[FAIL] {:<26} HTTP {} (namespace `{}` not found)",
            "rest.namespace",
            ns_res.status.unwrap_or(200),
            prof.namespace
        );
    } else {
        failed = true;
        println!(
            "[FAIL] {:<26} {}",
            "rest.namespace",
            ns_res
                .failure_excerpt()
                .unwrap_or_else(|| "GET namespaces failed".to_string())
        );
    }

    // 4. Read-only seed fixture checks
    let orders_res = probe
        .get_json(
            &format!(
                "/v1/{discovered_prefix}/namespaces/{}/tables/orders_v2",
                prof.namespace
            ),
            &[],
        )
        .await;
    if orders_res.is_success() {
        println!(
            "[OK]   {:<26} HTTP {}",
            "fixture.orders_v2",
            orders_res.status.unwrap_or(200)
        );
    } else {
        failed = true;
        println!(
            "[FAIL] {:<26} {}",
            "fixture.orders_v2",
            orders_res
                .failure_excerpt()
                .unwrap_or_else(|| "missing orders_v2".to_string())
        );
    }

    if prof.enable_v3_checks {
        let v3_res = probe
            .get_json(
                &format!(
                    "/v1/{discovered_prefix}/namespaces/{}/tables/events_v3_managed",
                    prof.namespace
                ),
                &[],
            )
            .await;
        if v3_res.is_success() {
            println!(
                "[OK]   {:<26} HTTP {}",
                "fixture.events_v3_managed",
                v3_res.status.unwrap_or(200)
            );
        } else {
            failed = true;
            println!(
                "[FAIL] {:<26} {}",
                "fixture.events_v3_managed",
                v3_res
                    .failure_excerpt()
                    .unwrap_or_else(|| "missing events_v3_managed".to_string())
            );
        }
    }

    if prof.enable_view_checks {
        let view_res = probe
            .get_json(
                &format!(
                    "/v1/{discovered_prefix}/namespaces/{}/views/active_orders_view",
                    prof.namespace
                ),
                &[],
            )
            .await;
        if view_res.is_success() {
            println!(
                "[OK]   {:<26} HTTP {}",
                "fixture.active_orders_view",
                view_res.status.unwrap_or(200)
            );
        } else {
            println!(
                "[WARN] {:<26} {} (informational)",
                "fixture.active_orders_view",
                view_res
                    .failure_excerpt()
                    .unwrap_or_else(|| "unavailable".to_string())
            );
        }
    }

    if prof.enable_abac_checks {
        let abac_res = probe
            .get_json(
                &format!(
                    "/v1/{discovered_prefix}/namespaces/{}/tables/abac_customers",
                    prof.namespace
                ),
                &[],
            )
            .await;
        if abac_res.status == Some(403) || abac_res.is_success() {
            println!(
                "[OK]   {:<26} HTTP {}",
                "fixture.abac_customers",
                abac_res.status.unwrap_or(0)
            );
        } else {
            println!(
                "[WARN] {:<26} {} (informational)",
                "fixture.abac_customers",
                abac_res
                    .failure_excerpt()
                    .unwrap_or_else(|| "unexpected response".to_string())
            );
        }
    }

    // 5. Engine driver probes
    for kind in engine_list {
        let avail = driver_for(kind).probe().await;
        if avail.available {
            println!(
                "[OK]   {:<26} {} (ready)",
                format!("engine.{}", avail.engine),
                avail.version
            );
        } else {
            failed = true;
            println!(
                "[FAIL] {:<26} {}",
                format!("engine.{}", avail.engine),
                avail
                    .reason
                    .unwrap_or_else(|| "runtime unavailable".to_string())
            );
        }
    }

    if failed {
        println!("preflight FAILED — resolve the [FAIL] items above before live capture.");
        Ok(2)
    } else {
        println!("preflight PASSED — all required checks and engine drivers are ready.");
        Ok(0)
    }
}

fn format_report(report: &ConformanceReport, format: &str) -> Result<String, CliError> {
    match format.trim().to_ascii_lowercase().as_str() {
        "markdown" | "md" => Ok(render_markdown_report(report)),
        "html" => Ok(render_html_report(report)),
        "json" => Ok(render_json_report(report)?),
        "junit" | "xml" => Ok(render_junit_report(report)),
        "badge" | "svg" => Ok(render_badge_svg(report)),
        other => Err(CliError::InvalidFormat(other.to_string())),
    }
}

fn format_diff(diff: &ReportDiff, format: &str) -> Result<String, CliError> {
    match format.trim().to_ascii_lowercase().as_str() {
        "markdown" | "md" => Ok(render_diff_markdown(diff)),
        "html" => Ok(render_diff_html(diff)),
        "json" => Ok(render_diff_json(diff)?),
        other => Err(CliError::InvalidDiffFormat(other.to_string())),
    }
}

const PROFILE_UNITY_CATALOG: &str = r#"# Databricks Unity Catalog Iceberg REST profile
#
# Supported Databricks authentication paths (export before running `icegauge`):
#   1. Personal Access Token (PAT) or OAuth access key (`icegauge` sends HTTP `Bearer` auth):
#        export DATABRICKS_TOKEN="dapi..."
#        # or inline via Databricks CLI OAuth profile:
#        #   DATABRICKS_TOKEN="$(databricks auth token -p explorer -o json | jq -r .access_token)"
#   2. Workspace OAuth M2M Service Principal (token endpoint at /oidc/v1/token):
#        export DATABRICKS_CLIENT_ID="<sp-application-id>"
#        export DATABRICKS_CLIENT_SECRET="<sp-oauth-secret>"
#        export DATABRICKS_OAUTH_TOKEN_URI="https://${DATABRICKS_HOST}/oidc/v1/token"
#   Note: Unity Catalog does NOT expose the deprecated Iceberg REST /v1/oauth/tokens endpoint.

name = "unity-catalog"
catalog_uri = "https://${DATABRICKS_HOST}/api/2.1/unity-catalog/iceberg-rest"
warehouse = "icegauge_r2"
namespace = "icegauge_tck"
auth_mode = "oauth2"
vended_credentials = true
enable_v3_checks = true
enable_view_checks = true
enable_abac_checks = true
"#;

const PROFILE_LAKEKEEPER: &str = r#"name = "lakekeeper"
catalog_uri = "http://127.0.0.1:8181/catalog"
warehouse = "icegauge"
namespace = "tck"
auth_mode = "none"
vended_credentials = false
enable_v3_checks = true
enable_view_checks = true
enable_abac_checks = false
"#;

const PROFILE_LOCAL_POLARIS: &str = r#"name = "local-polaris"
catalog_uri = "http://127.0.0.1:8181/api/catalog"
warehouse = "icegauge"
namespace = "tck"
auth_mode = "none"
vended_credentials = false
enable_v3_checks = true
enable_view_checks = true
enable_abac_checks = false
"#;

const PROFILE_AWS_S3_TABLES: &str = r#"# AWS S3 Tables Iceberg REST endpoint profile
# Export AWS_REGION and AWS_S3_TABLES_TOKEN (or use an AWS SigV4 proxy) before running `icegauge`:
#   export AWS_REGION="us-east-1"
#   export ICEGAUGE_TOKEN="<bearer-or-proxy-token>"

name = "aws-s3-tables"
catalog_uri = "https://s3tables.${AWS_REGION}.amazonaws.com/iceberg"
warehouse = "${AWS_S3_TABLES_BUCKET_ARN}"
namespace = "icegauge_tck"
auth_mode = "oauth2"
vended_credentials = true
enable_v3_checks = false
enable_view_checks = false
enable_abac_checks = false
"#;

const PROFILE_NESSIE: &str = r#"# Project Nessie Iceberg REST Catalog profile (local or self-hosted)
# Override catalog_uri or run `docker run -p 19120:19120 ghcr.io/projectnessie/nessie:latest`.

name = "nessie"
catalog_uri = "http://127.0.0.1:19120/iceberg"
warehouse = "main"
namespace = "icegauge_tck"
auth_mode = "none"
vended_credentials = false
enable_v3_checks = false
enable_view_checks = true
enable_abac_checks = false
"#;

const PROFILE_GRAVITINO: &str = r#"# Apache Gravitino Iceberg REST Catalog profile (local or self-hosted)

name = "gravitino"
catalog_uri = "http://127.0.0.1:9001/iceberg"
warehouse = "icegauge_catalog"
namespace = "icegauge_tck"
auth_mode = "none"
vended_credentials = false
enable_v3_checks = false
enable_view_checks = true
enable_abac_checks = false
"#;

fn profile_template(name: &str) -> Result<&'static str, CliError> {
    match name.trim().to_ascii_lowercase().as_str() {
        "unity-catalog" | "uc" | "databricks" => Ok(PROFILE_UNITY_CATALOG),
        "lakekeeper" => Ok(PROFILE_LAKEKEEPER),
        "polaris" | "local-polaris" => Ok(PROFILE_LOCAL_POLARIS),
        "aws-s3-tables" | "s3-tables" | "s3tables" => Ok(PROFILE_AWS_S3_TABLES),
        "nessie" => Ok(PROFILE_NESSIE),
        "gravitino" => Ok(PROFILE_GRAVITINO),
        other => Err(CliError::InvalidTemplate(other.to_string())),
    }
}

async fn run_doctor(cassettes_root: &Path) -> Result<i32, CliError> {
    println!("icegauge doctor v{}", env!("CARGO_PKG_VERSION"));
    let mut issues = 0usize;

    for kind in [
        EngineKind::IcebergRust,
        EngineKind::DataFusion,
        EngineKind::DuckDb,
        EngineKind::PyIceberg,
    ] {
        let avail = driver_for(kind).probe().await;
        if avail.available {
            println!("[OK]   engine.{:<14} {}", avail.engine, avail.version);
        } else {
            let reason = avail
                .reason
                .unwrap_or_else(|| "runtime unavailable".to_string());
            println!("[WARN] engine.{:<14} {}", avail.engine, reason);
            if matches!(kind, EngineKind::IcebergRust | EngineKind::DataFusion) {
                issues += 1;
            }
        }
    }

    if cassettes_root.exists() {
        let mut checked_dirs = 0usize;
        if let Ok(entries) = std::fs::read_dir(cassettes_root) {
            let mut dirs: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|v| v.path()))
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for dir in dirs {
                match verify_cassette_dir(&dir) {
                    Ok(count) => {
                        checked_dirs += 1;
                        println!(
                            "[OK]   cassettes.{:<11} {} file(s) clean",
                            dir.file_name().and_then(|n| n.to_str()).unwrap_or("dir"),
                            count
                        );
                    }
                    Err(err) => {
                        issues += 1;
                        println!("[FAIL] cassettes ({}): {}", dir.display(), err);
                    }
                }
            }
        }
        if checked_dirs == 0 {
            if let Ok(count) = verify_cassette_dir(cassettes_root) {
                println!("[OK]   cassettes             {} file(s) clean", count);
            }
        }
    } else {
        println!(
            "[INFO] cassettes root `{}` not present in cwd (pass `--cassettes <DIR>` to verify)",
            cassettes_root.display()
        );
    }

    if issues == 0 {
        println!("doctor PASSED — core runtime and cassettes healthy.");
        Ok(0)
    } else {
        println!("doctor found {issues} issue(s).");
        Ok(1)
    }
}

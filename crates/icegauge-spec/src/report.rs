//! Structured conformance report types, latency percentiles, and Markdown/JSON renderers.

use crate::checks::{all_checks, CheckSpec, CheckSuite};
use crate::error::SpecError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::fmt::Write as _;

/// Execution outcome for a single engine + conformance check pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckStatus {
    Pass,
    Fail,
    Unsupported,
    Skipped,
}

impl CheckStatus {
    /// Short icon token used inside Markdown compatibility matrices.
    pub fn badge(&self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Unsupported => "UNSUPPORTED",
            Self::Skipped => "SKIPPED",
        }
    }
}

impl fmt::Display for CheckStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.badge())
    }
}

/// Scrubbed HTTP request/response evidence linked from report matrix cells.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckEvidence {
    pub request: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_excerpt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cassette_hint: Option<String>,
}

/// Detailed result for one conformance check executed by one engine.
///
/// Captures exact HTTP status codes, Iceberg REST `ErrorModel` JSON payloads,
/// engine versions, p50/p95 latencies, and concise stderr/diagnostic excerpts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckOutcome {
    pub check_id: String,
    pub suite: CheckSuite,
    pub engine: String,
    pub engine_version: String,
    pub status: CheckStatus,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub http_status: Option<u16>,
    pub error_model: Option<serde_json::Value>,
    pub stderr_excerpt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<CheckEvidence>,
}

/// Aggregate per-engine summary for a conformance run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineSummary {
    pub engine: String,
    pub engine_version: String,
    pub available: bool,
    pub pass: usize,
    pub fail: usize,
    pub unsupported: usize,
    pub skipped: usize,
    pub p50_ms: f64,
    pub p95_ms: f64,
}

/// Complete multi-engine conformance report serialized as JSON or rendered to Markdown.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConformanceReport {
    pub schema_version: String,
    pub generated_at: String,
    pub profile_name: String,
    pub catalog_uri: String,
    pub warehouse: String,
    pub namespace: String,
    pub engines: Vec<EngineSummary>,
    pub outcomes: Vec<CheckOutcome>,
}

/// Computes the nearest-rank percentile (`p` in `0.0..=100.0`) over millisecond latency samples.
pub fn percentile_ms(samples: &[f64], p: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sorted: Vec<f64> = samples
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .collect();
    if sorted.is_empty() {
        return 0.0;
    }
    sorted.sort_by(|a, b| a.total_cmp(b));
    let clamped = p.clamp(0.0, 100.0);
    if clamped == 0.0 {
        return round_ms(sorted[0]);
    }
    let rank = ((clamped / 100.0) * sorted.len() as f64).ceil() as usize;
    let idx = rank.saturating_sub(1).min(sorted.len() - 1);
    round_ms(sorted[idx])
}

fn round_ms(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Aggregates [`EngineSummary`] rows from a slice of [`CheckOutcome`].
pub fn summarize_engines(
    ordered_engines: &[(String, String, bool)],
    outcomes: &[CheckOutcome],
) -> Vec<EngineSummary> {
    ordered_engines
        .iter()
        .map(|(engine, version, available)| {
            let eng_outcomes: Vec<&CheckOutcome> =
                outcomes.iter().filter(|o| o.engine == *engine).collect();
            let mut pass = 0;
            let mut fail = 0;
            let mut unsupported = 0;
            let mut skipped = 0;
            let mut latencies = Vec::new();
            for o in eng_outcomes {
                match o.status {
                    CheckStatus::Pass => pass += 1,
                    CheckStatus::Fail => fail += 1,
                    CheckStatus::Unsupported => unsupported += 1,
                    CheckStatus::Skipped => skipped += 1,
                }
                if o.status != CheckStatus::Skipped && o.p50_ms > 0.0 {
                    latencies.push(o.p50_ms);
                }
            }
            EngineSummary {
                engine: engine.clone(),
                engine_version: version.clone(),
                available: *available,
                pass,
                fail,
                unsupported,
                skipped,
                p50_ms: percentile_ms(&latencies, 50.0),
                p95_ms: percentile_ms(&latencies, 95.0),
            }
        })
        .collect()
}

struct Footnote<'a> {
    index: usize,
    outcome: &'a CheckOutcome,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct FootnoteKey {
    engine: String,
    badge: String,
    http_status: Option<u16>,
    error_model: String,
    stderr: String,
    evidence: String,
}

/// Renders a publication-ready Markdown compatibility matrix with p50/p95 latencies
/// and detailed HTTP status / Iceberg REST `ErrorModel` footnotes.
pub fn render_markdown_report(report: &ConformanceReport) -> String {
    let clean = crate::scrub::scrub_report(report);
    let report = &clean;
    let mut out = String::new();
    let _ = writeln!(out, "# icegauge Compatibility Matrix\n");
    let _ = writeln!(
        out,
        "- **Profile:** `{}` (`warehouse={}`, `namespace={}`)",
        report.profile_name, report.warehouse, report.namespace
    );
    let _ = writeln!(out, "- **Catalog URI:** `{}`", report.catalog_uri);
    let _ = writeln!(out, "- **Generated At:** `{}`", report.generated_at);
    let _ = writeln!(out);

    // Engine summary table
    let _ = writeln!(out, "## Engine Summary\n");
    let _ = writeln!(
        out,
        "| Engine | Version | Available | Pass | Fail | Unsupported | Skipped | p50 (ms) | p95 (ms) |"
    );
    let _ = writeln!(
        out,
        "| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |"
    );
    for eng in &report.engines {
        let avail = if eng.available { "yes" } else { "no" };
        let _ = writeln!(
            out,
            "| `{}` | `{}` | {} | {} | {} | {} | {} | {:.2} | {:.2} |",
            eng.engine,
            eng.engine_version,
            avail,
            eng.pass,
            eng.fail,
            eng.unsupported,
            eng.skipped,
            eng.p50_ms,
            eng.p95_ms
        );
    }
    let _ = writeln!(out);

    // Build lookup map (check_id, engine) -> &CheckOutcome
    let mut by_key: BTreeMap<(&str, &str), &CheckOutcome> = BTreeMap::new();
    for o in &report.outcomes {
        by_key.insert((o.check_id.as_str(), o.engine.as_str()), o);
    }

    // Determine ordered checks present in report (or registry order)
    let registry = all_checks();
    let mut ordered_checks: Vec<CheckSpec> = registry
        .into_iter()
        .filter(|spec| report.outcomes.iter().any(|o| o.check_id == spec.id))
        .collect();
    if ordered_checks.is_empty() {
        ordered_checks = all_checks();
    }

    let engine_names: Vec<&str> = report.engines.iter().map(|e| e.engine.as_str()).collect();
    let mut footnotes: Vec<Footnote<'_>> = Vec::new();
    let mut footnote_dedup: BTreeMap<FootnoteKey, usize> = BTreeMap::new();

    let _ = writeln!(out, "## Conformance Matrix\n");
    let mut header = String::from("| Suite | Check | Description |");
    let mut sep = String::from("| --- | --- | --- |");
    for eng in &engine_names {
        let _ = write!(header, " `{eng}` |");
        sep.push_str(" --- |");
    }
    let _ = writeln!(out, "{header}");
    let _ = writeln!(out, "{sep}");

    for spec in &ordered_checks {
        let mut row = format!(
            "| {} | `{}` | {} |",
            spec.suite.slug(),
            spec.id,
            escape_pipe(spec.title)
        );
        for eng in &engine_names {
            if let Some(outcome) = by_key.get(&(spec.id, *eng)) {
                let needs_footnote = outcome.status != CheckStatus::Pass
                    || outcome.error_model.is_some()
                    || outcome.http_status.is_some_and(|code| code >= 400)
                    || outcome.evidence.is_some();
                let footnote_marker = if needs_footnote {
                    let err_str = outcome
                        .error_model
                        .as_ref()
                        .map(|v| v.to_string())
                        .unwrap_or_default();
                    let stderr_str = outcome.stderr_excerpt.clone().unwrap_or_default();
                    let ev_str = outcome
                        .evidence
                        .as_ref()
                        .map(|e| {
                            format!(
                                "{}|{}",
                                e.request,
                                e.response_excerpt.as_deref().unwrap_or("")
                            )
                        })
                        .unwrap_or_default();
                    let dedup_key = FootnoteKey {
                        engine: outcome.engine.clone(),
                        badge: outcome.status.badge().to_string(),
                        http_status: outcome.http_status,
                        error_model: err_str,
                        stderr: stderr_str,
                        evidence: ev_str,
                    };
                    let idx = if let Some(&existing_idx) = footnote_dedup.get(&dedup_key) {
                        existing_idx
                    } else {
                        let new_idx = footnotes.len() + 1;
                        footnotes.push(Footnote {
                            index: new_idx,
                            outcome,
                        });
                        footnote_dedup.insert(dedup_key, new_idx);
                        new_idx
                    };
                    format!(" [^{idx}]")
                } else {
                    String::new()
                };

                let cell = if outcome.status == CheckStatus::Skipped {
                    format!("SKIPPED{footnote_marker}")
                } else {
                    format!(
                        "{} ({:.2}/{:.2} ms){}",
                        outcome.status.badge(),
                        outcome.p50_ms,
                        outcome.p95_ms,
                        footnote_marker
                    )
                };
                let _ = write!(row, " {cell} |");
            } else {
                row.push_str(" - |");
            }
        }
        let _ = writeln!(out, "{row}");
    }

    if !footnotes.is_empty() {
        let _ = writeln!(out, "\n## Error & Diagnostic Footnotes\n");
        for fn_item in footnotes {
            let o = fn_item.outcome;
            let http_part = o
                .http_status
                .map(|c| format!("HTTP {c}"))
                .unwrap_or_else(|| "HTTP n/a".to_string());
            let _ = writeln!(
                out,
                "[^{idx}]: **`{}` / `{}`** (`{}` v`{}`, `{}`) — {http_part}",
                o.engine,
                o.check_id,
                o.status.badge(),
                o.engine_version,
                o.suite.slug(),
                idx = fn_item.index
            );
            if let Some(ev) = &o.evidence {
                let _ = writeln!(out, "    - `request`: {}", format_inline_code(&ev.request));
                if let Some(excerpt) = &ev.response_excerpt {
                    let concise = truncate_excerpt(excerpt, 220);
                    if !concise.is_empty() {
                        let _ = writeln!(out, "    - `response`: {}", format_inline_code(&concise));
                    }
                }
            }
            if let Some(err_json) = &o.error_model {
                let compact =
                    serde_json::to_string(err_json).unwrap_or_else(|_| err_json.to_string());
                let _ = writeln!(out, "    - `ErrorModel`: {}", format_inline_code(&compact));
            }
            if let Some(stderr) = &o.stderr_excerpt {
                let concise = truncate_excerpt(stderr, 220);
                if !concise.is_empty() {
                    let _ = writeln!(out, "    - `stderr`: {}", format_inline_code(&concise));
                }
            }
            if let Some(notes) = &o.notes {
                let clean = collapse_whitespace(notes);
                if !clean.is_empty() {
                    let _ = writeln!(out, "    - `notes`: {clean}");
                }
            }
        }
    }

    out
}

fn collapse_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Truncates a diagnostic excerpt to `max_chars` characters after normalizing whitespace.
pub fn truncate_excerpt(s: &str, max_chars: usize) -> String {
    let clean = collapse_whitespace(s);
    if clean.chars().count() <= max_chars {
        return clean;
    }
    let keep = max_chars.saturating_sub(3);
    let mut out: String = clean.chars().take(keep).collect();
    out.push_str("...");
    out
}

/// Formats `s` as a CommonMark/GFM-safe inline code span even when `s` contains backticks.
pub fn format_inline_code(s: &str) -> String {
    let mut max_run = 0usize;
    let mut current = 0usize;
    for ch in s.chars() {
        if ch == '`' {
            current += 1;
            max_run = max_run.max(current);
        } else {
            current = 0;
        }
    }
    let fence = "`".repeat(max_run + 1);
    if s.starts_with('`') || s.ends_with('`') {
        format!("{fence} {s} {fence}")
    } else {
        format!("{fence}{s}{fence}")
    }
}

fn escape_pipe(s: &str) -> String {
    s.replace('|', "\\|")
}

/// Serializes a scrubbed [`ConformanceReport`] as pretty-printed JSON.
pub fn render_json_report(report: &ConformanceReport) -> Result<String, SpecError> {
    let clean = crate::scrub::scrub_report(report);
    Ok(serde_json::to_string_pretty(&clean)?)
}

/// Escapes HTML special characters (`&`, `<`, `>`, `"`, `'`) to prevent XSS or broken markup.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Renders a self-contained, zero-dependency HTML compatibility matrix with light/dark
/// theme support, suite & status filtering, live search, latency metrics, progress bars,
/// Print/PDF styles, and copyable interactive Evidence/ErrorModel footnotes.
pub fn render_html_report(report: &ConformanceReport) -> String {
    let clean = crate::scrub::scrub_report(report);
    let report = &clean;
    let mut by_key: BTreeMap<(&str, &str), &CheckOutcome> = BTreeMap::new();
    for o in &report.outcomes {
        by_key.insert((o.check_id.as_str(), o.engine.as_str()), o);
    }

    let registry = all_checks();
    let mut ordered_checks: Vec<CheckSpec> = registry
        .into_iter()
        .filter(|spec| report.outcomes.iter().any(|o| o.check_id == spec.id))
        .collect();
    if ordered_checks.is_empty() {
        ordered_checks = all_checks();
    }

    let mut out = String::new();
    let _ = writeln!(out, "<!DOCTYPE html>");
    let _ = writeln!(out, "<html lang=\"en\">");
    let _ = writeln!(out, "<head>");
    let _ = writeln!(out, "<meta charset=\"utf-8\">");
    let _ = writeln!(
        out,
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"
    );
    let _ = writeln!(
        out,
        "<title>icegauge Compatibility Matrix — {}</title>",
        escape_html(&report.profile_name)
    );
    let _ = writeln!(out, "<style>");
    out.push_str(
        r#":root {
  --bg: #ffffff; --surface: #f6f8fa; --surface-alt: #eef2f6; --border: #d0d7de; --text: #1f2328; --muted: #59636e;
  --pass-bg: #dafbe1; --pass-fg: #116329; --pass-bar: #1a7f37;
  --fail-bg: #ffebe9; --fail-fg: #cf222e; --fail-bar: #cf222e;
  --unsup-bg: #fff8c5; --unsup-fg: #9a6700; --unsup-bar: #bf8700;
  --skip-bg: #eaeef2; --skip-fg: #59636e; --skip-bar: #8c959f;
  --accent: #0969da; --accent-soft: rgba(9, 105, 218, 0.12);
  --shadow: 0 1px 2px rgba(31, 35, 40, 0.05);
}
@media (prefers-color-scheme: dark) {
  :root:not([data-theme="light"]) {
    --bg: #0d1117; --surface: #161b22; --surface-alt: #1f2630; --border: #30363d; --text: #e6edf3; --muted: #8b949e;
    --pass-bg: #12261e; --pass-fg: #3fb950; --pass-bar: #2ea043;
    --fail-bg: #2d1418; --fail-fg: #f85149; --fail-bar: #f85149;
    --unsup-bg: #2c2210; --unsup-fg: #d29922; --unsup-bar: #d29922;
    --skip-bg: #21262d; --skip-fg: #8b949e; --skip-bar: #484f58;
    --accent: #58a6ff; --accent-soft: rgba(88, 166, 255, 0.15);
    --shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
  }
}
:root[data-theme="dark"] {
  --bg: #0d1117; --surface: #161b22; --surface-alt: #1f2630; --border: #30363d; --text: #e6edf3; --muted: #8b949e;
  --pass-bg: #12261e; --pass-fg: #3fb950; --pass-bar: #2ea043;
  --fail-bg: #2d1418; --fail-fg: #f85149; --fail-bar: #f85149;
  --unsup-bg: #2c2210; --unsup-fg: #d29922; --unsup-bar: #d29922;
  --skip-bg: #21262d; --skip-fg: #8b949e; --skip-bar: #484f58;
  --accent: #58a6ff; --accent-soft: rgba(88, 166, 255, 0.15);
  --shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
}
* { box-sizing: border-box; }
body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; margin: 0; padding: 1.75rem 1.5rem 2.5rem; background: var(--bg); color: var(--text); line-height: 1.5; }
.container { max-width: 1320px; margin: 0 auto; }
.topbar { display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: 1rem; margin-bottom: 1rem; }
.topbar h1 { margin: 0; font-size: 1.6rem; letter-spacing: -0.015em; }
.subtitle { color: var(--muted); font-size: 0.9rem; margin-top: 0.15rem; }
.header-actions { display: flex; flex-wrap: wrap; gap: 0.5rem; }
.action-btn { background: var(--surface); color: var(--text); border: 1px solid var(--border); border-radius: 7px; padding: 0.4rem 0.75rem; cursor: pointer; font-size: 0.83rem; font-weight: 500; box-shadow: var(--shadow); }
.action-btn:hover { border-color: var(--accent); color: var(--accent); }
.meta { color: var(--muted); font-size: 0.84rem; margin-bottom: 1.35rem; display: flex; flex-wrap: wrap; gap: 0.5rem 1rem; padding: 0.65rem 0.9rem; background: var(--surface); border: 1px solid var(--border); border-radius: 8px; }
.meta code { color: var(--text); }
.cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.9rem; margin-bottom: 1.35rem; }
.card { background: var(--surface); border: 1px solid var(--border); border-radius: 10px; padding: 0.95rem 1rem; box-shadow: var(--shadow); }
.card h3 { margin: 0 0 0.2rem 0; font-size: 1rem; }
.card .ver { color: var(--muted); font-size: 0.8rem; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; margin-bottom: 0.55rem; word-break: break-word; }
.card .counts { display: flex; flex-wrap: wrap; gap: 0.35rem; font-size: 0.78rem; }
.bar { height: 7px; display: flex; border-radius: 999px; overflow: hidden; background: var(--skip-bg); margin: 0.65rem 0 0.4rem 0; }
.bar-pass { background: var(--pass-bar); }
.bar-fail { background: var(--fail-bar); }
.bar-unsup { background: var(--unsup-bar); }
.bar-skip { background: var(--skip-bar); }
.toolbar { display: flex; flex-direction: column; gap: 0.65rem; margin-bottom: 1rem; padding: 0.75rem 0.9rem; background: var(--surface); border: 1px solid var(--border); border-radius: 10px; }
.toolbar-row { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.65rem; }
.filters { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; }
.filter-label { font-size: 0.78rem; font-weight: 600; color: var(--muted); margin-right: 0.15rem; }
.filter-btn { background: var(--bg); color: var(--text); border: 1px solid var(--border); border-radius: 6px; padding: 0.3rem 0.65rem; cursor: pointer; font-size: 0.82rem; }
.filter-btn:hover { border-color: var(--accent); }
.filter-btn.active { border-color: var(--accent); background: var(--accent-soft); color: var(--accent); font-weight: 600; }
.search-wrap { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; }
#search-input { background: var(--bg); color: var(--text); border: 1px solid var(--border); border-radius: 6px; padding: 0.38rem 0.65rem; font-size: 0.84rem; min-width: 240px; }
#search-input:focus { outline: 2px solid var(--accent-soft); border-color: var(--accent); }
.row-count { font-size: 0.8rem; color: var(--muted); }
.table-wrap { overflow-x: auto; border: 1px solid var(--border); border-radius: 10px; background: var(--bg); box-shadow: var(--shadow); }
table { width: 100%; border-collapse: collapse; font-size: 0.85rem; margin: 0; }
th, td { border-bottom: 1px solid var(--border); border-right: 1px solid var(--border); padding: 0.6rem 0.7rem; text-align: left; vertical-align: top; }
th:last-child, td:last-child { border-right: none; }
tbody tr:last-child td { border-bottom: none; }
tbody tr:hover { background: var(--surface); }
thead th { position: sticky; top: 0; z-index: 2; background: var(--surface-alt); font-weight: 600; white-space: nowrap; border-bottom: 2px solid var(--border); }
code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.8rem; }
.badge { display: inline-block; padding: 0.12rem 0.48rem; border-radius: 999px; font-weight: 600; font-size: 0.73rem; letter-spacing: 0.01em; }
.badge-PASS { background: var(--pass-bg); color: var(--pass-fg); }
.badge-FAIL { background: var(--fail-bg); color: var(--fail-fg); }
.badge-UNSUPPORTED { background: var(--unsup-bg); color: var(--unsup-fg); }
.badge-SKIPPED { background: var(--skip-bg); color: var(--skip-fg); }
.lat { color: var(--muted); font-size: 0.76rem; margin-top: 0.22rem; display: block; }
details { margin-top: 0.4rem; border-radius: 6px; }
details.highlight { outline: 2px solid var(--accent); outline-offset: 2px; }
summary { cursor: pointer; color: var(--accent); font-size: 0.77rem; font-weight: 500; user-select: none; }
.ev-box { margin-top: 0.35rem; padding: 0.45rem; background: var(--surface); border: 1px solid var(--border); border-radius: 6px; }
.ev-head { display: flex; justify-content: flex-end; margin-bottom: 0.25rem; }
.copy-btn { background: var(--bg); color: var(--muted); border: 1px solid var(--border); border-radius: 4px; padding: 0.14rem 0.45rem; font-size: 0.72rem; cursor: pointer; }
.copy-btn:hover { color: var(--accent); border-color: var(--accent); }
pre { background: var(--bg); border: 1px solid var(--border); padding: 0.45rem; border-radius: 5px; overflow-x: auto; white-space: pre-wrap; word-break: break-word; margin: 0.3rem 0 0 0; max-width: 420px; }
.empty-state { padding: 1.5rem; text-align: center; color: var(--muted); display: none; }
tr.hidden { display: none; }
@media print {
  body { padding: 0; background: #ffffff; color: #1f2328; }
  .header-actions, .toolbar, .copy-btn { display: none !important; }
  .table-wrap { overflow: visible; border: none; box-shadow: none; }
  thead th { position: static; }
}
@media (max-width: 720px) {
  body { padding: 1rem 0.75rem; }
  #search-input { min-width: 100%; }
}
"#,
    );
    let _ = writeln!(out, "</style>");
    let _ = writeln!(out, "</head>");
    let _ = writeln!(out, "<body>");
    let _ = writeln!(out, "<div class=\"container\">");

    let _ = writeln!(
        out,
        "<div class=\"topbar\"><div><h1>icegauge Compatibility Matrix</h1><div class=\"subtitle\">Multi-engine Iceberg REST conformance &amp; diagnostic matrix</div></div><div class=\"header-actions\"><button type=\"button\" id=\"theme-toggle\" class=\"action-btn\" onclick=\"toggleTheme()\">Toggle Theme</button><button type=\"button\" class=\"action-btn\" onclick=\"window.print()\">Print / PDF</button></div></div>"
    );

    let _ = writeln!(
        out,
        "<div class=\"meta\"><span><strong>Profile:</strong> <code>{}</code></span><span><strong>Warehouse:</strong> <code>{}</code></span><span><strong>Namespace:</strong> <code>{}</code></span><span><strong>Catalog:</strong> <code>{}</code></span><span><strong>Generated:</strong> <code>{}</code></span></div>",
        escape_html(&report.profile_name),
        escape_html(&report.warehouse),
        escape_html(&report.namespace),
        escape_html(&report.catalog_uri),
        escape_html(&report.generated_at),
    );

    // Engine cards with segmented pass-rate progress bar
    let _ = writeln!(out, "<div class=\"cards\">");
    for eng in &report.engines {
        let total = (eng.pass + eng.fail + eng.unsupported + eng.skipped).max(1) as f64;
        let pass_pct = (eng.pass as f64 * 100.0) / total;
        let fail_pct = (eng.fail as f64 * 100.0) / total;
        let unsup_pct = (eng.unsupported as f64 * 100.0) / total;
        let skip_pct = (eng.skipped as f64 * 100.0) / total;
        let _ = writeln!(
            out,
            "<div class=\"card\"><h3><code>{}</code></h3><div class=\"ver\">v{} &middot; available={}</div><div class=\"counts\"><span class=\"badge badge-PASS\">{} PASS</span><span class=\"badge badge-FAIL\">{} FAIL</span><span class=\"badge badge-UNSUPPORTED\">{} UNSUP</span><span class=\"badge badge-SKIPPED\">{} SKIP</span></div><div class=\"bar\" aria-label=\"Check status breakdown\"><div class=\"bar-pass\" style=\"width:{:.2}%\"></div><div class=\"bar-fail\" style=\"width:{:.2}%\"></div><div class=\"bar-unsup\" style=\"width:{:.2}%\"></div><div class=\"bar-skip\" style=\"width:{:.2}%\"></div></div><span class=\"lat\">p50 {:.2} ms / p95 {:.2} ms</span></div>",
            escape_html(&eng.engine),
            escape_html(&eng.engine_version),
            if eng.available { "yes" } else { "no" },
            eng.pass,
            eng.fail,
            eng.unsupported,
            eng.skipped,
            pass_pct,
            fail_pct,
            unsup_pct,
            skip_pct,
            eng.p50_ms,
            eng.p95_ms
        );
    }
    let _ = writeln!(out, "</div>");

    // Interactive filter toolbar (suites, statuses, live search, evidence toggle)
    let _ = writeln!(out, "<div class=\"toolbar\">");
    let _ = writeln!(out, "<div class=\"toolbar-row\"><div class=\"filters\" role=\"group\" aria-label=\"Filter by suite\"><span class=\"filter-label\">Suite:</span><button type=\"button\" class=\"filter-btn active\" data-suite-btn=\"all\" onclick=\"setSuite('all', this)\">All Suites</button>");
    for suite in CheckSuite::all() {
        let _ = write!(
            out,
            "<button type=\"button\" class=\"filter-btn\" data-suite-btn=\"{}\" onclick=\"setSuite('{}', this)\">{}</button>",
            escape_html(suite.slug()),
            escape_html(suite.slug()),
            escape_html(suite.display_name()),
        );
    }
    let _ = writeln!(
        out,
        "</div><div class=\"search-wrap\"><input id=\"search-input\" type=\"search\" placeholder=\"Search checks, engines, errors...\" aria-label=\"Search checks\" oninput=\"setSearch(this.value)\"><button type=\"button\" id=\"toggle-evidence\" class=\"action-btn\" onclick=\"toggleAllEvidence()\">Expand All Evidence</button></div></div>"
    );
    let _ = writeln!(
        out,
        "<div class=\"toolbar-row\"><div class=\"filters\" role=\"group\" aria-label=\"Filter by verdict\"><span class=\"filter-label\">Verdict:</span><button type=\"button\" class=\"filter-btn active\" data-status-btn=\"all\" onclick=\"setStatus('all', this)\">All Verdicts</button><button type=\"button\" class=\"filter-btn\" data-status-btn=\"fail\" onclick=\"setStatus('fail', this)\">Has FAIL</button><button type=\"button\" class=\"filter-btn\" data-status-btn=\"unsupported\" onclick=\"setStatus('unsupported', this)\">Has UNSUPPORTED</button><button type=\"button\" class=\"filter-btn\" data-status-btn=\"pass\" onclick=\"setStatus('pass', this)\">All PASS</button></div><span id=\"row-count\" class=\"row-count\"></span></div>"
    );
    let _ = writeln!(out, "</div>");

    // Conformance table
    let _ = writeln!(
        out,
        "<div class=\"table-wrap\"><table id=\"matrix\"><thead><tr><th>Suite</th><th>Check</th><th>Description</th>"
    );
    for eng in &report.engines {
        let _ = write!(out, "<th><code>{}</code></th>", escape_html(&eng.engine));
    }
    let _ = writeln!(out, "</tr></thead><tbody>");

    for spec in &ordered_checks {
        let row_outcomes: Vec<&CheckOutcome> = report
            .engines
            .iter()
            .filter_map(|eng| by_key.get(&(spec.id, eng.engine.as_str())).copied())
            .collect();
        let has_fail = row_outcomes.iter().any(|o| o.status == CheckStatus::Fail);
        let has_unsup = row_outcomes
            .iter()
            .any(|o| o.status == CheckStatus::Unsupported);
        let all_pass =
            !row_outcomes.is_empty() && row_outcomes.iter().all(|o| o.status == CheckStatus::Pass);

        let _ = writeln!(
            out,
            "<tr data-suite=\"{}\" data-has-fail=\"{}\" data-has-unsup=\"{}\" data-all-pass=\"{}\"><td><code>{}</code></td><td><code>{}</code></td><td>{}</td>",
            escape_html(spec.suite.slug()),
            has_fail,
            has_unsup,
            all_pass,
            escape_html(spec.suite.slug()),
            escape_html(spec.id),
            escape_html(spec.title),
        );
        for eng in &report.engines {
            if let Some(o) = by_key.get(&(spec.id, eng.engine.as_str())) {
                let badge = o.status.badge();
                let _ = write!(
                    out,
                    "<td><span class=\"badge badge-{badge}\">{badge}</span>"
                );
                if o.status != CheckStatus::Skipped {
                    let _ = write!(
                        out,
                        "<span class=\"lat\">{:.2} / {:.2} ms</span>",
                        o.p50_ms, o.p95_ms
                    );
                }
                let has_diag = o.http_status.is_some_and(|c| c >= 400)
                    || o.error_model.is_some()
                    || o.evidence.is_some()
                    || (o.status != CheckStatus::Pass
                        && (o.stderr_excerpt.is_some() || o.notes.is_some()));
                if has_diag {
                    let http_lbl = o
                        .http_status
                        .map(|c| format!("HTTP {c}"))
                        .unwrap_or_else(|| "Evidence".to_string());
                    let anchor_id = format!(
                        "ev-{}-{}",
                        o.check_id.replace('.', "-"),
                        o.engine.replace('.', "-")
                    );
                    let _ = write!(
                        out,
                        "<details id=\"{}\"><summary>{}</summary><div class=\"ev-box\"><div class=\"ev-head\"><button type=\"button\" class=\"copy-btn\" onclick=\"copyEvidence(this)\">Copy</button></div><div class=\"ev-body\">",
                        escape_html(&anchor_id),
                        escape_html(&http_lbl)
                    );
                    if let Some(ev) = &o.evidence {
                        let _ = write!(
                            out,
                            "<pre>Request: {}</pre>",
                            escape_html(&truncate_excerpt(&ev.request, 260))
                        );
                        if let Some(excerpt) = &ev.response_excerpt {
                            let _ = write!(
                                out,
                                "<pre>Response: {}</pre>",
                                escape_html(&truncate_excerpt(excerpt, 260))
                            );
                        }
                    }
                    if let Some(em) = &o.error_model {
                        let pretty =
                            serde_json::to_string_pretty(em).unwrap_or_else(|_| em.to_string());
                        let _ = write!(out, "<pre>ErrorModel:\n{}</pre>", escape_html(&pretty));
                    }
                    if let Some(stderr) = &o.stderr_excerpt {
                        let _ = write!(
                            out,
                            "<pre>Stderr: {}</pre>",
                            escape_html(&truncate_excerpt(stderr, 260))
                        );
                    }
                    if let Some(notes) = &o.notes {
                        let _ = write!(
                            out,
                            "<span class=\"lat\">Notes: {}</span>",
                            escape_html(notes)
                        );
                    }
                    let _ = write!(out, "</div></div></details>");
                }
                let _ = write!(out, "</td>");
            } else {
                let _ = write!(out, "<td>-</td>");
            }
        }
        let _ = writeln!(out, "</tr>");
    }
    let _ = writeln!(out, "</tbody></table>");
    let _ = writeln!(
        out,
        "<div id=\"empty-state\" class=\"empty-state\">No conformance checks match the active filters.</div></div>"
    );

    out.push_str(
        r#"<script>
let activeSuite = 'all';
let activeStatus = 'all';
let searchQuery = '';
let evidenceExpanded = false;

function applyFilters() {
  const rows = document.querySelectorAll('#matrix tbody tr');
  let visible = 0;
  const q = searchQuery.trim().toLowerCase();
  rows.forEach(tr => {
    const suiteOk = activeSuite === 'all' || tr.dataset.suite === activeSuite;
    const statusOk =
      activeStatus === 'all' ||
      (activeStatus === 'fail' && tr.dataset.hasFail === 'true') ||
      (activeStatus === 'unsupported' && tr.dataset.hasUnsup === 'true') ||
      (activeStatus === 'pass' && tr.dataset.allPass === 'true');
    const searchOk = !q || tr.textContent.toLowerCase().includes(q);
    const show = suiteOk && statusOk && searchOk;
    tr.classList.toggle('hidden', !show);
    if (show) visible += 1;
  });
  const countEl = document.getElementById('row-count');
  if (countEl) {
    countEl.textContent = 'Showing ' + visible + ' of ' + rows.length + ' checks';
  }
  const emptyEl = document.getElementById('empty-state');
  if (emptyEl) {
    emptyEl.style.display = visible === 0 ? 'block' : 'none';
  }
}

function setSuite(slug, btn) {
  activeSuite = slug;
  document.querySelectorAll('[data-suite-btn]').forEach(b => b.classList.remove('active'));
  btn.classList.add('active');
  applyFilters();
}

function setStatus(kind, btn) {
  activeStatus = kind;
  document.querySelectorAll('[data-status-btn]').forEach(b => b.classList.remove('active'));
  btn.classList.add('active');
  applyFilters();
}

function setSearch(val) {
  searchQuery = val || '';
  applyFilters();
}

function toggleAllEvidence() {
  evidenceExpanded = !evidenceExpanded;
  document.querySelectorAll('#matrix tbody tr:not(.hidden) details').forEach(d => {
    d.open = evidenceExpanded;
  });
  const btn = document.getElementById('toggle-evidence');
  if (btn) {
    btn.textContent = evidenceExpanded ? 'Collapse All Evidence' : 'Expand All Evidence';
  }
}

function toggleTheme() {
  const root = document.documentElement;
  const current = root.dataset.theme ||
    (window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
  const next = current === 'dark' ? 'light' : 'dark';
  root.dataset.theme = next;
  updateThemeButton(next);
}

function updateThemeButton(theme) {
  const btn = document.getElementById('theme-toggle');
  if (btn) {
    btn.textContent = theme === 'dark' ? 'Light Mode' : 'Dark Mode';
  }
}

function copyEvidence(btn) {
  const box = btn.closest('.ev-box');
  const body = box ? box.querySelector('.ev-body') : null;
  const text = body ? body.innerText.trim() : '';
  if (!text) return;
  const done = () => {
    const prev = btn.textContent;
    btn.textContent = 'Copied';
    setTimeout(() => { btn.textContent = prev; }, 1400);
  };
  if (navigator.clipboard && navigator.clipboard.writeText) {
    navigator.clipboard.writeText(text).then(done).catch(() => {});
  } else {
    const ta = document.createElement('textarea');
    ta.value = text;
    document.body.appendChild(ta);
    ta.select();
    try { document.execCommand('copy'); done(); } catch (_) {}
    document.body.removeChild(ta);
  }
}

function openHashEvidence() {
  const hash = window.location.hash ? window.location.hash.slice(1) : '';
  if (!hash) return;
  const el = document.getElementById(hash);
  if (el && el.tagName === 'DETAILS') {
    document.querySelectorAll('details.highlight').forEach(d => d.classList.remove('highlight'));
    el.open = true;
    el.classList.add('highlight');
    el.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }
}

window.addEventListener('DOMContentLoaded', () => {
  const prefersDark = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  updateThemeButton(document.documentElement.dataset.theme || (prefersDark ? 'dark' : 'light'));
  applyFilters();
  openHashEvidence();
});
window.addEventListener('hashchange', openHashEvidence);
</script>
"#,
    );
    let _ = writeln!(out, "</div></body></html>");
    out
}

/// Renders a scrubbed JUnit XML report (`<testsuites>`) grouped by engine for native CI test integration.
pub fn render_junit_report(report: &ConformanceReport) -> String {
    let clean = crate::scrub::scrub_report(report);
    let mut out = String::new();
    let _ = writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");

    let mut total_tests = 0usize;
    let mut total_failures = 0usize;
    let mut total_skipped = 0usize;
    for eng in &clean.engines {
        let eng_outcomes: Vec<&CheckOutcome> = clean
            .outcomes
            .iter()
            .filter(|o| o.engine == eng.engine)
            .collect();
        total_tests += eng_outcomes.len();
        total_failures += eng_outcomes
            .iter()
            .filter(|o| o.status == CheckStatus::Fail)
            .count();
        total_skipped += eng_outcomes
            .iter()
            .filter(|o| matches!(o.status, CheckStatus::Unsupported | CheckStatus::Skipped))
            .count();
    }

    let _ = writeln!(
        out,
        "<testsuites name=\"icegauge\" tests=\"{total_tests}\" failures=\"{total_failures}\" skipped=\"{total_skipped}\">"
    );

    for eng in &clean.engines {
        let eng_outcomes: Vec<&CheckOutcome> = clean
            .outcomes
            .iter()
            .filter(|o| o.engine == eng.engine)
            .collect();
        let failures = eng_outcomes
            .iter()
            .filter(|o| o.status == CheckStatus::Fail)
            .count();
        let skipped = eng_outcomes
            .iter()
            .filter(|o| matches!(o.status, CheckStatus::Unsupported | CheckStatus::Skipped))
            .count();
        let total_time_s: f64 = eng_outcomes.iter().map(|o| o.p50_ms / 1000.0).sum();

        let _ = writeln!(
            out,
            "  <testsuite name=\"{}\" tests=\"{}\" failures=\"{failures}\" skipped=\"{skipped}\" time=\"{total_time_s:.3}\" timestamp=\"{}\">",
            escape_html(&eng.engine),
            eng_outcomes.len(),
            escape_html(&clean.generated_at),
        );
        for o in eng_outcomes {
            let secs = o.p50_ms / 1000.0;
            let classname = format!("icegauge.{}.{}", clean.profile_name, o.suite.slug());
            match o.status {
                CheckStatus::Pass => {
                    let _ = writeln!(
                        out,
                        "    <testcase classname=\"{}\" name=\"{}\" time=\"{secs:.4}\"/>",
                        escape_html(&classname),
                        escape_html(&o.check_id),
                    );
                }
                CheckStatus::Fail => {
                    let msg = o
                        .stderr_excerpt
                        .as_deref()
                        .or(o.notes.as_deref())
                        .unwrap_or("Conformance check failed");
                    let body = o
                        .error_model
                        .as_ref()
                        .and_then(|v| serde_json::to_string_pretty(v).ok())
                        .unwrap_or_else(|| msg.to_string());
                    let _ = writeln!(
                        out,
                        "    <testcase classname=\"{}\" name=\"{}\" time=\"{secs:.4}\">",
                        escape_html(&classname),
                        escape_html(&o.check_id),
                    );
                    let _ = writeln!(
                        out,
                        "      <failure message=\"{}\" type=\"ConformanceFailure\">{}</failure>",
                        escape_html(&truncate_excerpt(msg, 200)),
                        escape_html(&body),
                    );
                    let _ = writeln!(out, "    </testcase>");
                }
                CheckStatus::Unsupported | CheckStatus::Skipped => {
                    let msg = o
                        .stderr_excerpt
                        .as_deref()
                        .or(o.notes.as_deref())
                        .unwrap_or("Unsupported or skipped");
                    let _ = writeln!(
                        out,
                        "    <testcase classname=\"{}\" name=\"{}\" time=\"{secs:.4}\">",
                        escape_html(&classname),
                        escape_html(&o.check_id),
                    );
                    let _ = writeln!(
                        out,
                        "      <skipped message=\"{}\"/>",
                        escape_html(&truncate_excerpt(msg, 200)),
                    );
                    let _ = writeln!(out, "    </testcase>");
                }
            }
        }
        let _ = writeln!(out, "  </testsuite>");
    }

    let _ = writeln!(out, "</testsuites>");
    out
}

/// Renders a self-contained SVG status badge summarizing supported-check pass rate (`pass/(pass+fail)`).
pub fn render_badge_svg(report: &ConformanceReport) -> String {
    let clean = crate::scrub::scrub_report(report);
    let pass: usize = clean.engines.iter().map(|e| e.pass).sum();
    let fail: usize = clean.engines.iter().map(|e| e.fail).sum();
    let unsup: usize = clean.engines.iter().map(|e| e.unsupported).sum();

    let label = format!("icegauge ({})", clean.warehouse);
    let value = if fail == 0 {
        format!("{pass} pass / {unsup} unsup")
    } else {
        format!("{pass}/{} pass ({fail} fail)", pass + fail)
    };
    let color = if fail == 0 { "#1a7f37" } else { "#bf8700" };

    let label_w = (label.len() as usize * 7 + 16).max(88);
    let value_w = (value.len() as usize * 7 + 16).max(96);
    let total_w = label_w + value_w;
    let label_x = label_w / 2;
    let value_x = label_w + value_w / 2;

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total_w}\" height=\"20\" role=\"img\" aria-label=\"{}: {}\">\n  <linearGradient id=\"s\" x2=\"0\" y2=\"100%\"><stop offset=\"0\" stop-color=\"#bbb\" stop-opacity=\".1\"/><stop offset=\"1\" stop-opacity=\".1\"/></linearGradient>\n  <clipPath id=\"r\"><rect width=\"{total_w}\" height=\"20\" rx=\"3\" fill=\"#fff\"/></clipPath>\n  <g clip-path=\"url(#r)\">\n    <rect width=\"{label_w}\" height=\"20\" fill=\"#555\"/>\n    <rect x=\"{label_w}\" width=\"{value_w}\" height=\"20\" fill=\"{color}\"/>\n    <rect width=\"{total_w}\" height=\"20\" fill=\"url(#s)\"/>\n  </g>\n  <g fill=\"#fff\" text-anchor=\"middle\" font-family=\"Verdana,Geneva,DejaVu Sans,sans-serif\" font-size=\"11\">\n    <text x=\"{label_x}\" y=\"14\">{}</text>\n    <text x=\"{value_x}\" y=\"14\">{}</text>\n  </g>\n</svg>\n",
        escape_html(&label),
        escape_html(&value),
        escape_html(&label),
        escape_html(&value),
    )
}

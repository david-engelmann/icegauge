//! Regression diff engine and JSON/Markdown/HTML renderers comparing two [`ConformanceReport`] runs.

use crate::checks::{all_checks, CheckSpec, CheckSuite};
use crate::error::SpecError;
use crate::report::{
    escape_html, format_inline_code, truncate_excerpt, CheckStatus, ConformanceReport,
};
use crate::scrub::scrub_report;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Classification of how a single `(engine, check_id)` cell changed from baseline to candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    /// Previously passed (`Pass`) and now fails or became unsupported (`Fail` / `Unsupported`).
    Regression,
    /// Previously `Fail` or `Unsupported` and now passes (`Pass`).
    Fixed,
    /// Transitioned between non-pass states (e.g. `Fail` <-> `Unsupported` or `Skipped`).
    Changed,
    /// Added in the candidate report without a corresponding baseline outcome.
    Added,
    /// Present in baseline but omitted in the candidate report.
    Removed,
    /// Same status across baseline and candidate.
    Unchanged,
}

impl DiffKind {
    /// Canonical uppercase badge label for Markdown/HTML outputs.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Regression => "REGRESSION",
            Self::Fixed => "FIXED",
            Self::Changed => "CHANGED",
            Self::Added => "ADDED",
            Self::Removed => "REMOVED",
            Self::Unchanged => "UNCHANGED",
        }
    }
}

/// Per-cell diff entry between baseline and candidate reports.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffEntry {
    pub check_id: String,
    pub suite: Option<CheckSuite>,
    pub engine: String,
    pub kind: DiffKind,
    pub baseline_status: Option<CheckStatus>,
    pub candidate_status: Option<CheckStatus>,
    pub baseline_p50_ms: Option<f64>,
    pub candidate_p50_ms: Option<f64>,
    pub p50_delta_ms: Option<f64>,
    pub baseline_http_status: Option<u16>,
    pub candidate_http_status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_note: Option<String>,
}

/// High-level transition counts across all compared `(engine, check_id)` pairs.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiffSummary {
    pub total: usize,
    pub regressions: usize,
    pub fixed: usize,
    pub changed: usize,
    pub added: usize,
    pub removed: usize,
    pub unchanged: usize,
}

/// Structured comparison between two scrubbed [`ConformanceReport`]s.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportDiff {
    pub schema_version: String,
    pub baseline_profile: String,
    pub candidate_profile: String,
    pub baseline_warehouse: String,
    pub candidate_warehouse: String,
    pub baseline_generated_at: String,
    pub candidate_generated_at: String,
    pub summary: DiffSummary,
    pub entries: Vec<DiffEntry>,
}

fn round_delta(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn classify_transition(baseline: Option<CheckStatus>, candidate: Option<CheckStatus>) -> DiffKind {
    match (baseline, candidate) {
        (Some(b), Some(c)) if b == c => DiffKind::Unchanged,
        (Some(CheckStatus::Pass), Some(CheckStatus::Fail | CheckStatus::Unsupported)) => {
            DiffKind::Regression
        }
        (Some(CheckStatus::Fail | CheckStatus::Unsupported), Some(CheckStatus::Pass)) => {
            DiffKind::Fixed
        }
        (Some(_), Some(_)) => DiffKind::Changed,
        (None, Some(_)) => DiffKind::Added,
        (Some(_), None) => DiffKind::Removed,
        (None, None) => DiffKind::Unchanged,
    }
}

/// Computes a scrubbed per-cell diff between `baseline` and `candidate`.
pub fn diff_reports(baseline: &ConformanceReport, candidate: &ConformanceReport) -> ReportDiff {
    let base = scrub_report(baseline);
    let cand = scrub_report(candidate);

    let mut base_map = BTreeMap::new();
    for o in &base.outcomes {
        base_map.insert((o.engine.as_str(), o.check_id.as_str()), o);
    }
    let mut cand_map = BTreeMap::new();
    for o in &cand.outcomes {
        cand_map.insert((o.engine.as_str(), o.check_id.as_str()), o);
    }

    let mut check_order: BTreeMap<&str, (usize, CheckSpec)> = BTreeMap::new();
    for (idx, spec) in all_checks().into_iter().enumerate() {
        check_order.insert(spec.id, (idx, spec));
    }

    let mut all_keys: BTreeSet<(String, String)> = BTreeSet::new();
    for (eng, cid) in base_map.keys().chain(cand_map.keys()) {
        all_keys.insert(((*eng).to_string(), (*cid).to_string()));
    }

    let mut ordered_keys: Vec<(String, String)> = all_keys.into_iter().collect();
    ordered_keys.sort_by(|(ea, ca), (eb, cb)| {
        let ord_a = check_order
            .get(ca.as_str())
            .map(|(i, _)| *i)
            .unwrap_or(usize::MAX);
        let ord_b = check_order
            .get(cb.as_str())
            .map(|(i, _)| *i)
            .unwrap_or(usize::MAX);
        ord_a.cmp(&ord_b).then_with(|| ea.cmp(eb))
    });

    let mut summary = DiffSummary::default();
    let mut entries = Vec::with_capacity(ordered_keys.len());

    for (engine, check_id) in ordered_keys {
        let b = base_map.get(&(engine.as_str(), check_id.as_str())).copied();
        let c = cand_map.get(&(engine.as_str(), check_id.as_str())).copied();
        let b_status = b.map(|o| o.status);
        let c_status = c.map(|o| o.status);
        let kind = classify_transition(b_status, c_status);

        summary.total += 1;
        match kind {
            DiffKind::Regression => summary.regressions += 1,
            DiffKind::Fixed => summary.fixed += 1,
            DiffKind::Changed => summary.changed += 1,
            DiffKind::Added => summary.added += 1,
            DiffKind::Removed => summary.removed += 1,
            DiffKind::Unchanged => summary.unchanged += 1,
        }

        let b_p50 = b.map(|o| o.p50_ms);
        let c_p50 = c.map(|o| o.p50_ms);
        let delta = match (b_p50, c_p50) {
            (Some(bv), Some(cv)) => Some(round_delta(cv - bv)),
            _ => None,
        };

        entries.push(DiffEntry {
            suite: c.map(|o| o.suite).or_else(|| b.map(|o| o.suite)),
            check_id,
            engine,
            kind,
            baseline_status: b_status,
            candidate_status: c_status,
            baseline_p50_ms: b_p50,
            candidate_p50_ms: c_p50,
            p50_delta_ms: delta,
            baseline_http_status: b.and_then(|o| o.http_status),
            candidate_http_status: c.and_then(|o| o.http_status),
            baseline_note: b.and_then(|o| {
                o.stderr_excerpt
                    .clone()
                    .or_else(|| o.notes.clone())
                    .map(|s| truncate_excerpt(&s, 140))
            }),
            candidate_note: c.and_then(|o| {
                o.stderr_excerpt
                    .clone()
                    .or_else(|| o.notes.clone())
                    .map(|s| truncate_excerpt(&s, 140))
            }),
        });
    }

    ReportDiff {
        schema_version: "1.0".to_string(),
        baseline_profile: base.profile_name,
        candidate_profile: cand.profile_name,
        baseline_warehouse: base.warehouse,
        candidate_warehouse: cand.warehouse,
        baseline_generated_at: base.generated_at,
        candidate_generated_at: cand.generated_at,
        summary,
        entries,
    }
}

/// Renders a [`ReportDiff`] as pretty-printed JSON.
pub fn render_diff_json(diff: &ReportDiff) -> Result<String, SpecError> {
    Ok(serde_json::to_string_pretty(diff)?)
}

/// Renders a [`ReportDiff`] as Markdown highlighting status regressions, fixes, and latency deltas.
pub fn render_diff_markdown(diff: &ReportDiff) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# icegauge Conformance Diff\n");
    let _ = writeln!(
        out,
        "- **Baseline:** `{}` (`warehouse={}`, `{}`)",
        diff.baseline_profile, diff.baseline_warehouse, diff.baseline_generated_at
    );
    let _ = writeln!(
        out,
        "- **Candidate:** `{}` (`warehouse={}`, `{}`)\n",
        diff.candidate_profile, diff.candidate_warehouse, diff.candidate_generated_at
    );

    let s = &diff.summary;
    let _ = writeln!(out, "## Summary\n");
    let _ = writeln!(
        out,
        "| Total | Regressions | Fixed | Changed | Added | Removed | Unchanged |"
    );
    let _ = writeln!(out, "| ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    let _ = writeln!(
        out,
        "| {} | {} | {} | {} | {} | {} | {} |\n",
        s.total, s.regressions, s.fixed, s.changed, s.added, s.removed, s.unchanged
    );

    let changed_entries: Vec<&DiffEntry> = diff
        .entries
        .iter()
        .filter(|e| e.kind != DiffKind::Unchanged)
        .collect();

    if changed_entries.is_empty() {
        let _ = writeln!(
            out,
            "No verdict changes between `{}` and `{}`.",
            diff.baseline_profile, diff.candidate_profile
        );
        return out;
    }

    let _ = writeln!(out, "## Verdict Changes\n");
    let _ = writeln!(
        out,
        "| Diff | Engine | Check | Baseline | Candidate | p50 Delta (ms) | Notes |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | ---: | --- |");

    for e in changed_entries {
        let b_str = e.baseline_status.map(|st| st.badge()).unwrap_or("-");
        let c_str = e.candidate_status.map(|st| st.badge()).unwrap_or("-");
        let delta_str = e
            .p50_delta_ms
            .map(|d| format!("{d:+.2}"))
            .unwrap_or_else(|| "-".to_string());
        let note_str = e
            .candidate_note
            .as_deref()
            .or(e.baseline_note.as_deref())
            .map(|n| format_inline_code(&n.replace('|', "/")))
            .unwrap_or_else(|| "-".to_string());
        let _ = writeln!(
            out,
            "| {} | `{}` | `{}` | {} | {} | {} | {} |",
            e.kind.label(),
            e.engine,
            e.check_id,
            b_str,
            c_str,
            delta_str,
            note_str
        );
    }

    out
}

/// Renders a self-contained, zero-dependency HTML diff report with interactive transition filters.
pub fn render_diff_html(diff: &ReportDiff) -> String {
    let mut out = String::new();
    let s = &diff.summary;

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
        "<title>icegauge Diff — {} vs {}</title>",
        escape_html(&diff.baseline_profile),
        escape_html(&diff.candidate_profile)
    );
    let _ = writeln!(out, "<style>");
    out.push_str(
        r#":root {
  --bg: #ffffff; --surface: #f6f8fa; --surface-alt: #eef2f6; --border: #d0d7de; --text: #1f2328; --muted: #59636e;
  --reg-bg: #ffebe9; --reg-fg: #cf222e;
  --fix-bg: #dafbe1; --fix-fg: #116329;
  --chg-bg: #fff8c5; --chg-fg: #9a6700;
  --neu-bg: #eaeef2; --neu-fg: #59636e;
  --accent: #0969da; --accent-soft: rgba(9, 105, 218, 0.12);
}
@media (prefers-color-scheme: dark) {
  :root:not([data-theme="light"]) {
    --bg: #0d1117; --surface: #161b22; --surface-alt: #1f2630; --border: #30363d; --text: #e6edf3; --muted: #8b949e;
    --reg-bg: #2d1418; --reg-fg: #f85149;
    --fix-bg: #12261e; --fix-fg: #3fb950;
    --chg-bg: #2c2210; --chg-fg: #d29922;
    --neu-bg: #21262d; --neu-fg: #8b949e;
    --accent: #58a6ff; --accent-soft: rgba(88, 166, 255, 0.15);
  }
}
:root[data-theme="dark"] {
  --bg: #0d1117; --surface: #161b22; --surface-alt: #1f2630; --border: #30363d; --text: #e6edf3; --muted: #8b949e;
  --reg-bg: #2d1418; --reg-fg: #f85149;
  --fix-bg: #12261e; --fix-fg: #3fb950;
  --chg-bg: #2c2210; --chg-fg: #d29922;
  --neu-bg: #21262d; --neu-fg: #8b949e;
  --accent: #58a6ff; --accent-soft: rgba(88, 166, 255, 0.15);
}
* { box-sizing: border-box; }
body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; margin: 0; padding: 1.75rem 1.5rem 2.5rem; background: var(--bg); color: var(--text); line-height: 1.5; }
.container { max-width: 1280px; margin: 0 auto; }
.topbar { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: flex-start; gap: 1rem; margin-bottom: 1rem; }
.topbar h1 { margin: 0; font-size: 1.55rem; }
.sub { color: var(--muted); font-size: 0.9rem; margin-top: 0.2rem; }
.btn { background: var(--surface); color: var(--text); border: 1px solid var(--border); border-radius: 7px; padding: 0.4rem 0.75rem; cursor: pointer; font-size: 0.83rem; }
.btn:hover { border-color: var(--accent); color: var(--accent); }
.meta { display: flex; flex-wrap: wrap; gap: 0.6rem 1.25rem; background: var(--surface); border: 1px solid var(--border); border-radius: 8px; padding: 0.7rem 0.95rem; font-size: 0.85rem; margin-bottom: 1.2rem; }
.cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.75rem; margin-bottom: 1.2rem; }
.card { background: var(--surface); border: 1px solid var(--border); border-radius: 9px; padding: 0.8rem 0.95rem; }
.card .num { font-size: 1.5rem; font-weight: 700; line-height: 1.2; }
.card .lbl { font-size: 0.78rem; color: var(--muted); }
.filters { display: flex; flex-wrap: wrap; gap: 0.45rem; align-items: center; justify-content: space-between; margin-bottom: 1rem; padding: 0.7rem 0.9rem; background: var(--surface); border: 1px solid var(--border); border-radius: 9px; }
.pills { display: flex; flex-wrap: wrap; gap: 0.4rem; }
.pill { background: var(--bg); color: var(--text); border: 1px solid var(--border); border-radius: 6px; padding: 0.3rem 0.65rem; cursor: pointer; font-size: 0.82rem; }
.pill.active { border-color: var(--accent); background: var(--accent-soft); color: var(--accent); font-weight: 600; }
.table-wrap { overflow-x: auto; border: 1px solid var(--border); border-radius: 10px; }
table { width: 100%; border-collapse: collapse; font-size: 0.85rem; }
th, td { border-bottom: 1px solid var(--border); border-right: 1px solid var(--border); padding: 0.55rem 0.7rem; text-align: left; vertical-align: top; }
th:last-child, td:last-child { border-right: none; }
tbody tr:last-child td { border-bottom: none; }
thead th { position: sticky; top: 0; background: var(--surface-alt); font-weight: 600; border-bottom: 2px solid var(--border); white-space: nowrap; }
code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.8rem; }
td code { overflow-wrap: anywhere; word-break: break-word; }
td:last-child { max-width: 460px; overflow-wrap: anywhere; }
.badge { display: inline-block; padding: 0.12rem 0.48rem; border-radius: 999px; font-weight: 600; font-size: 0.73rem; }
.badge-REGRESSION { background: var(--reg-bg); color: var(--reg-fg); }
.badge-FIXED { background: var(--fix-bg); color: var(--fix-fg); }
.badge-CHANGED, .badge-ADDED, .badge-REMOVED { background: var(--chg-bg); color: var(--chg-fg); }
.badge-UNCHANGED { background: var(--neu-bg); color: var(--neu-fg); }
tr.hidden { display: none; }
"#,
    );
    let _ = writeln!(out, "</style></head><body><div class=\"container\">");
    let _ = writeln!(
        out,
        "<div class=\"topbar\"><div><h1>icegauge Conformance Diff</h1><div class=\"sub\">Comparing <code>{}</code> &rarr; <code>{}</code></div></div><button type=\"button\" id=\"theme-toggle\" class=\"btn\" onclick=\"toggleTheme()\">Toggle Theme</button></div>",
        escape_html(&diff.baseline_profile),
        escape_html(&diff.candidate_profile)
    );
    let _ = writeln!(
        out,
        "<div class=\"meta\"><span><strong>Baseline:</strong> <code>{}</code> ({})</span><span><strong>Candidate:</strong> <code>{}</code> ({})</span></div>",
        escape_html(&diff.baseline_warehouse),
        escape_html(&diff.baseline_generated_at),
        escape_html(&diff.candidate_warehouse),
        escape_html(&diff.candidate_generated_at),
    );

    let _ = writeln!(out, "<div class=\"cards\">");
    for (lbl, val) in [
        ("Total Pairs", s.total),
        ("Regressions", s.regressions),
        ("Fixed", s.fixed),
        ("Changed", s.changed),
        ("Unchanged", s.unchanged),
    ] {
        let _ = writeln!(
            out,
            "<div class=\"card\"><div class=\"num\">{val}</div><div class=\"lbl\">{lbl}</div></div>"
        );
    }
    let _ = writeln!(out, "</div>");

    let default_kind = if s.regressions + s.fixed + s.changed + s.added + s.removed > 0 {
        "changes"
    } else {
        "all"
    };
    let _ = writeln!(
        out,
        "<div class=\"filters\"><div class=\"pills\"><button type=\"button\" class=\"pill {chg_active}\" data-kind-btn=\"changes\" onclick=\"setKind('changes', this)\">Changes Only</button><button type=\"button\" class=\"pill\" data-kind-btn=\"regression\" onclick=\"setKind('regression', this)\">Regressions ({})</button><button type=\"button\" class=\"pill\" data-kind-btn=\"fixed\" onclick=\"setKind('fixed', this)\">Fixed ({})</button><button type=\"button\" class=\"pill {all_active}\" data-kind-btn=\"all\" onclick=\"setKind('all', this)\">All ({})</button></div><span id=\"diff-count\" class=\"sub\"></span></div>",
        s.regressions,
        s.fixed,
        s.total,
        chg_active = if default_kind == "changes" { "active" } else { "" },
        all_active = if default_kind == "all" { "active" } else { "" }
    );

    let _ = writeln!(
        out,
        "<div class=\"table-wrap\"><table id=\"diff-table\"><thead><tr><th>Diff</th><th>Engine</th><th>Check</th><th>Baseline</th><th>Candidate</th><th>p50 Delta (ms)</th><th>Diagnostic</th></tr></thead><tbody>"
    );
    for e in &diff.entries {
        let kind_slug = match e.kind {
            DiffKind::Regression => "regression",
            DiffKind::Fixed => "fixed",
            DiffKind::Changed => "changed",
            DiffKind::Added => "added",
            DiffKind::Removed => "removed",
            DiffKind::Unchanged => "unchanged",
        };
        let b_str = e.baseline_status.map(|v| v.badge()).unwrap_or("-");
        let c_str = e.candidate_status.map(|v| v.badge()).unwrap_or("-");
        let delta_str = e
            .p50_delta_ms
            .map(|d| format!("{d:+.2}"))
            .unwrap_or_else(|| "-".to_string());
        let note_str = e
            .candidate_note
            .as_deref()
            .or(e.baseline_note.as_deref())
            .unwrap_or("-");
        let _ = writeln!(
            out,
            "<tr data-kind=\"{kind_slug}\"><td><span class=\"badge badge-{lbl}\">{lbl}</span></td><td><code>{}</code></td><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td><td><code>{}</code></td></tr>",
            escape_html(&e.engine),
            escape_html(&e.check_id),
            escape_html(b_str),
            escape_html(c_str),
            escape_html(&delta_str),
            escape_html(note_str),
            lbl = e.kind.label(),
        );
    }
    let _ = writeln!(out, "</tbody></table></div>");

    let _ = writeln!(
        out,
        r#"<script>
let activeKind = '{default_kind}';
function applyKind() {{
  const rows = document.querySelectorAll('#diff-table tbody tr');
  let vis = 0;
  rows.forEach(tr => {{
    const k = tr.dataset.kind;
    const show = activeKind === 'all' ||
      (activeKind === 'changes' && k !== 'unchanged') ||
      k === activeKind;
    tr.classList.toggle('hidden', !show);
    if (show) vis += 1;
  }});
  const el = document.getElementById('diff-count');
  if (el) el.textContent = 'Showing ' + vis + ' of ' + rows.length + ' pairs';
}}
function setKind(k, btn) {{
  activeKind = k;
  document.querySelectorAll('[data-kind-btn]').forEach(b => b.classList.remove('active'));
  btn.classList.add('active');
  applyKind();
}}
function toggleTheme() {{
  const root = document.documentElement;
  const cur = root.dataset.theme || (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
  root.dataset.theme = cur === 'dark' ? 'light' : 'dark';
}}
window.addEventListener('DOMContentLoaded', applyKind);
</script></div></body></html>"#
    );
    out
}

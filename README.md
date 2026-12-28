<div align="center">

<a href="https://icegauge.localhouse.dev/">
  <img src="https://david-engelmann.github.io/icegauge/social-preview.png" alt="icegauge — Multi-Engine Apache Iceberg REST Conformance Suite & VCR Replay Proxy" width="100%">
</a>

<h3>Executable multi-engine conformance suite, compatibility matrix generator, regression diff tool,<br>and token-scrubbing VCR replay proxy for Apache Iceberg REST catalogs.</h3>

<p>
  <a href="https://github.com/david-engelmann/icegauge/actions/workflows/ci.yml"><img src="https://github.com/david-engelmann/icegauge/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://crates.io/crates/icegauge-cli"><img src="https://img.shields.io/crates/v/icegauge-cli.svg?label=crates.io" alt="Crates.io"></a>
  <a href="https://pypi.org/project/icegauge-pyiceberg/"><img src="https://img.shields.io/pypi/v/icegauge-pyiceberg.svg?label=pypi" alt="PyPI"></a>
  <a href="https://icegauge.localhouse.dev/"><img src="https://img.shields.io/badge/Live%20Portal-icegauge.localhouse.dev-0ea5e9" alt="Live Matrix Portal"></a>
  <a href="https://github.com/david-engelmann/icegauge/blob/main/LICENSE"><img src="https://img.shields.io/badge/License-MIT-3b82f6.svg" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/Rust-1.95%2B-f97316.svg" alt="MSRV Rust 1.95+">
</p>

<p>
  <strong><a href="https://icegauge.localhouse.dev/">Live Matrix Portal</a></strong> &nbsp;&middot;&nbsp;
  <a href="https://icegauge.localhouse.dev/reports/databricks-uc-matrix.html">R2 Matrix</a> &nbsp;&middot;&nbsp;
  <a href="https://icegauge.localhouse.dev/reports/databricks-uc-s3-matrix.html">S3 Matrix</a> &nbsp;&middot;&nbsp;
  <a href="https://icegauge.localhouse.dev/reports/databricks-r2-vs-s3-diff.html">R2 vs S3 Diff</a> &nbsp;&middot;&nbsp;
  <a href="#30-second-quickstart">Quickstart</a> &nbsp;&middot;&nbsp;
  <a href="https://localhouse.dev">localhouse.dev</a> &nbsp;&middot;&nbsp;
  <a href="https://github.com/david-engelmann/icegauge/blob/main/COMPATIBILITY.md">Compatibility Report</a>
</p>

</div>

---

<div align="center">
  <a href="https://david-engelmann.github.io/icegauge/">
    <img src="https://david-engelmann.github.io/icegauge/assets/portal-moneyshot.png" alt="icegauge Live Compatibility Portal showing hero, install switcher, 4-engine scorecards, and interactive Databricks Unity Catalog matrix" width="100%">
  </a>
  <br>
  <sub><b>Interactive Compatibility Portal</b> &mdash; Browse live Databricks UC (Cloudflare R2 &amp; Workspace S3) matrices, latency percentiles, regression diffs, and offline CLI demos at <a href="https://david-engelmann.github.io/icegauge/">david-engelmann.github.io/icegauge</a>.</sub>
</div>

---

## Why `icegauge`?

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>Multi-Engine Truth</strong><br>
      Runs <code>iceberg-rust 0.11.0</code>, <code>datafusion 54.2.0</code>, <code>duckdb 2.0.1</code>, and <code>pyiceberg 0.12.0</code> through the same 17 checks across 5 suites &mdash; recording exact HTTP statuses, <code>ErrorModel</code> payloads, and <code>p50</code>/<code>p95</code> latencies.
    </td>
    <td width="50%" valign="top">
      <strong>Zero-Spend Deterministic VCR</strong><br>
      Records live catalog traffic once and replays it offline forever with <code>icegauge replay</code> and <code>/_icegauge/coverage</code> &mdash; letting engine maintainers reproduce Unity Catalog quirks locally at <strong>$0 cloud spend</strong>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>Defense-in-Depth Secret Scrubbing</strong><br>
      Redacts PATs, OAuth tokens, JWTs, AWS/R2 STS keys, signed URLs, emails, and workspace hostnames <em>before</em> writing cassettes, reports, or logs &mdash; enforced by <code>verify-cassettes</code> and <code>verify-outputs</code> in CI.
    </td>
    <td width="50%" valign="top">
      <strong>CI-Native Regression Diffs &amp; Reports</strong><br>
      Gates PRs with <code>icegauge diff --fail-on-regression</code> (exit code <code>2</code>) and emits self-contained HTML matrices, Markdown, JSON, JUnit XML, and SVG pass-rate badges.
    </td>
  </tr>
</table>

---

## Visual Showcase

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <a href="https://david-engelmann.github.io/icegauge/reports/databricks-uc-matrix.html">
        <img src="https://david-engelmann.github.io/icegauge/assets/matrix-detail.png" alt="Interactive 4-Engine Compatibility Matrix with suite filters, latency percentiles, and expandable HTTP evidence" width="100%">
      </a>
      <br>
      <sub><b>Interactive 4-Engine Matrix &amp; Evidence</b><br>Filter by suite/verdict, search errors, and expand exact HTTP responses.</sub>
    </td>
    <td width="50%" align="center" valign="top">
      <a href="https://david-engelmann.github.io/icegauge/reports/databricks-r2-vs-s3-diff.html">
        <img src="https://david-engelmann.github.io/icegauge/assets/diff-showcase.png" alt="R2 vs S3 Regression Diff highlighting 6 regressions with p50 latency deltas and ForbiddenException diagnostics" width="100%">
      </a>
      <br>
      <sub><b>R2 vs S3 Regression Diff</b><br>Catch 6 ACL-driven <code>PASS &rarr; FAIL</code> regressions across 68 engine-check pairs.</sub>
    </td>
  </tr>
</table>

<div align="center">
  <img src="https://david-engelmann.github.io/icegauge/assets/terminal-demo.svg" alt="icegauge CLI demo showing icegauge doctor, icegauge diff --fail-on-regression, and icegauge verify-outputs zero-leak audit" width="100%">
  <br>
  <sub>Real offline output from <code>icegauge doctor</code>, <code>icegauge diff --fail-on-regression</code>, and <code>icegauge verify-outputs</code> across 128 repository files.</sub>
</div>

---

## Live Interactive Demo Pages

No local install required &mdash; every page below is self-contained (zero external JS/CSS) and hosted on GitHub Pages:

| Demo Page | What You Can Inspect | Raw Downloads |
| :--- | :--- | :--- |
| **[Compatibility Portal](https://david-engelmann.github.io/icegauge/)** | Hero switcher, 4-engine scorecards, tabbed matrix/diff viewer, and offline CLI demo | [SVG Badge](https://david-engelmann.github.io/icegauge/reports/databricks-uc-badge.svg) |
| **[Databricks UC &mdash; Cloudflare R2](https://david-engelmann.github.io/icegauge/reports/databricks-uc-matrix.html)** | 41 PASS / 3 FAIL / 24 UNSUP across 39 scrubbed cassettes (`icegauge_r2`) | [JSON](https://david-engelmann.github.io/icegauge/reports/databricks-uc-results.json) &middot; [MD](https://david-engelmann.github.io/icegauge/reports/databricks-uc-matrix.md) |
| **[Databricks UC &mdash; Workspace S3](https://david-engelmann.github.io/icegauge/reports/databricks-uc-s3-matrix.html)** | 35 PASS / 9 FAIL / 24 UNSUP across 30 scrubbed cassettes (`icegauge_s3`) | [JSON](https://david-engelmann.github.io/icegauge/reports/databricks-uc-s3-results.json) &middot; [MD](https://david-engelmann.github.io/icegauge/reports/databricks-uc-s3-matrix.md) |
| **[R2 vs S3 Regression Diff](https://david-engelmann.github.io/icegauge/reports/databricks-r2-vs-s3-diff.html)** | 68 pairs &middot; 6 `PASS -> FAIL` regressions with `p50` deltas &amp; `ForbiddenException` details | [MD](https://david-engelmann.github.io/icegauge/reports/databricks-r2-vs-s3-diff.md) |

---

## 30-Second Quickstart

### 1. Install

```bash
# Fast SHA-256 verified prebuilt binary (Linux x86_64, macOS arm64 / x86_64)
curl -fsSL https://get.localhouse.dev/icegauge | sh

# Or via cargo-binstall
cargo binstall icegauge-cli

# Or compile from crates.io (Rust 1.95+)
cargo install icegauge-cli --locked

# Optional: enable DuckDB + PyIceberg subprocess drivers
pip install icegauge-pyiceberg
```

> **Tip:** Native Rust drivers (`iceberg-rust` and `datafusion`) work with zero Python setup. Run `icegauge doctor` to verify optional `duckdb` (`iceberg` + `httpfs`) and `pyiceberg[pyarrow]` extras.

### 2. Replay Live Databricks Cassettes Offline ($0 Cloud Spend)

```bash
# Terminal 1: start deterministic replay proxy (39 scrubbed R2 cassettes)
icegauge replay --cassettes cassettes/databricks-uc-v3 --listen 127.0.0.1:8181 --coverage-out coverage.json

# Terminal 2: run all 4 engines, diff against baseline, and verify zero leaked secrets
DATABRICKS_HOST=127.0.0.1:8181 DATABRICKS_TOKEN=offline-replay \
icegauge run --profile profiles/unity-catalog.toml --catalog-uri http://127.0.0.1:8181 \
  --engines iceberg-rust,datafusion,duckdb,pyiceberg --out results.json

icegauge report --input results.json --format html --out matrix.html
icegauge diff --baseline reports/databricks-uc-results.json --candidate results.json --fail-on-regression
icegauge verify-outputs --path results.json --path matrix.html
```

### 3. Run Against Any Iceberg REST Catalog

Scaffold a ready-to-edit profile for `unity-catalog`, `lakekeeper`, `polaris`, `aws-s3-tables`, `nessie`, or `gravitino` (all 6 templates are embedded inside `icegauge-cli`):

```bash
icegauge init --template polaris --out my-polaris.toml

# Local Lakekeeper or Apache Polaris via Docker Compose
docker compose up -d
icegauge run --profile profiles/lakekeeper.toml --engines iceberg-rust,datafusion --format markdown
```

---

## Measured Databricks Unity Catalog Results (`2026-12-13`)

Captured live against Databricks Unity Catalog Iceberg REST across external Cloudflare R2 (`icegauge_r2`) and temporary workspace-default S3 (`icegauge_s3`). Full footnotes, request URIs, and upstream issue citations live in [COMPATIBILITY.md](https://github.com/david-engelmann/icegauge/blob/main/COMPATIBILITY.md).

| Engine | Version | R2 (`icegauge_r2`) P / F / U | S3 (`icegauge_s3`) P / F / U | Key Takeaway |
| :--- | :--- | :---: | :---: | :--- |
| **`iceberg-rust`** | `0.11.0` | **12 / 1 / 4** | **10 / 3 / 4** | Full v3 metadata/DV/lineage/VARIANT; `ViewCatalog` absent ([apache/iceberg-rust#490](https://github.com/apache/iceberg-rust/issues/490)) |
| **`datafusion`** | `54.2.0` (`iceberg-datafusion 0.11.0`) | **12 / 1 / 4** | **10 / 3 / 4** | Passes v2/v3 R2 reads &amp; writes; Spark SQL view resolution unsupported |
| **`duckdb`** | `2.0.1` (`iceberg` + `httpfs`) | **9 / 0 / 8** | **9 / 0 / 8** | Clean `ATTACH` reads (v2, v3 VARIANT, snapshots); no REST DDL writes |
| **`pyiceberg`** | `0.12.0` (`pyarrow 26.0.1`) | **8 / 1 / 8** | **6 / 3 / 8** | Passes v2 CRUD, R2 `PyArrowFileIO`, ABAC probe; v3 `variant` unsupported ([apache/iceberg-python#1887](https://github.com/apache/iceberg-python/issues/1887)) |

<details>
<summary><strong>Known Limitations &amp; Provider Differences</strong></summary>
<br>

- **UC OAuth endpoint (`disc.oauth_token`):** Databricks UC does not expose deprecated `POST /v1/oauth/tokens` (`404 ENDPOINT_NOT_FOUND`); workspace OAuth M2M uses `/oidc/v1/token` or HTTP auth tokens (`profiles/unity-catalog.toml`). Classified as `UNSUPPORTED` (provider gap).
- **Credential vending (`cred.vended_credentials`):** On `r2://` external storage and newly created workspace-default `s3://` catalogs, UC Iceberg REST returned empty `storage-credentials`, empty `config` credential keys, and empty `/credentials`. Customer-managed external S3 catalogs vend STS keys via `config` (`s3.access-key-id`, `s3.secret-access-key`, `s3.session-token`, `client.region`), which `icegauge` accepts alongside `storage-credentials`.
- **Workspace-default S3 REST writes:** `v2.create_table` and `v2.schema_evolution` fail with `403 ForbiddenException` on workspace-default S3 (`icegauge_s3`) unless external-location write privileges are granted, whereas external R2 (`icegauge_r2`) permits REST table creation and evolution.
- **Liquid clustering translation (`v3.partition_to_liquid_clustering`):** UC accepts partitioned `POST /tables`, appends empty `spec-id: 1`, and sets `write.object-storage.partitioned-paths: "false"`, while leaving `default-spec-id: 0` partitioned (`format-version: 2`) without clustering properties.
- **External UC Views &amp; PyIceberg v3:** `iceberg-rust 0.11.0`, `datafusion 54.2.0`, `duckdb 2.0.1`, and `pyiceberg 0.12.0` do not yet expose full Iceberg REST `ViewCatalog` APIs; `pyiceberg 0.12.0` rejects v3 `variant` columns during pydantic validation.

</details>

<details>
<summary><strong>Recording New Fixtures Safely</strong></summary>
<br>

1. Provision scratch seed tables and export `DATABRICKS_HOST` and `DATABRICKS_TOKEN` (see [DATABRICKS_CAPTURE.md](https://github.com/david-engelmann/icegauge/blob/main/DATABRICKS_CAPTURE.md)).
2. Verify dependencies and seed objects:
   ```bash
   icegauge preflight --profile profiles/unity-catalog.toml
   ```
3. Capture all 4 engines through the ephemeral scrubbing proxy:
   ```bash
   icegauge capture \
     --profile profiles/unity-catalog.toml \
     --out cassettes/my-catalog \
     --results-out reports/results.json \
     --markdown-out reports/matrix.md \
     --html-out reports/matrix.html
   ```
4. Audit every generated file (see [SECURITY.md](https://github.com/david-engelmann/icegauge/blob/main/SECURITY.md) for everything the scrubber redacts):
   ```bash
   icegauge verify-cassettes --cassettes cassettes/my-catalog
   icegauge verify-outputs --path cassettes/my-catalog --path reports
   ```

</details>

<details>
<summary><strong>CLI Exit Codes</strong></summary>
<br>

| Exit Code | Meaning |
| ---: | :--- |
| `0` | Command succeeded (`--fail-on-error` passed all non-unsupported checks, zero secret leaks found). |
| `1` | Operational failure, failed `preflight` check, invalid profile/JSON, or leaked secret detected. |
| `2` | Invalid CLI arguments (`clap`), failed checks with `--fail-on-error`, or regressions with `diff --fail-on-regression`. |

</details>

---

## Architecture &amp; Workspace Layout

<div align="center">
  <img src="https://david-engelmann.github.io/icegauge/assets/architecture.svg" alt="icegauge Architecture showing 4 engine drivers, VCR scrubbing proxy and leak gate, live catalogs and scrubbed cassettes, and conformance report outputs" width="100%">
</div>

<br>

| Path | Role |
| :--- | :--- |
| [`crates/icegauge-spec`](https://github.com/david-engelmann/icegauge/tree/main/crates/icegauge-spec) | 17-check registry (5 suites), TOML profiles, shared secret scrubber (`scrub` / `verify_path_no_secrets`), diff engine, and JSON / Markdown / HTML / JUnit / SVG renderers. |
| [`crates/icegauge-vcr`](https://github.com/david-engelmann/icegauge/tree/main/crates/icegauge-vcr) | Transparent HTTP recording proxy (`record`) and deterministic offline replay server (`replay`, `/_icegauge/coverage`) with automatic credential, JWT, signed-URL, email, and host scrubbing. |
| [`crates/icegauge-engines`](https://github.com/david-engelmann/icegauge/tree/main/crates/icegauge-engines) | Native Rust drivers (`iceberg-rust 0.11.0`, `datafusion 54.2.0` / `iceberg-datafusion 0.11.0`) plus subprocess adapters (`duckdb 2.0.1`, `pyiceberg 0.12.0`) in [`python/icegauge_pyiceberg/`](https://github.com/david-engelmann/icegauge/tree/main/python/icegauge_pyiceberg). |
| [`crates/icegauge-cli`](https://github.com/david-engelmann/icegauge/tree/main/crates/icegauge-cli) | `icegauge` CLI (`preflight`, `doctor`, `init`, `run`, `diff`, `record`, `replay`, `report`, `capture`, `verify-cassettes`, `verify-outputs`, `checks`) with 6 embedded profile templates. |
| [`docs/`](https://github.com/david-engelmann/icegauge/tree/main/docs) &amp; [`cassettes/`](https://github.com/david-engelmann/icegauge/tree/main/cassettes) | Self-contained GitHub Pages demo portal, Retina showcase assets, and 86 pre-scrubbed offline VCR cassettes (`databricks-uc-v3`, `databricks-uc-v3-s3`, `synthetic-uc`). |

---

## Part of [localhouse.dev](https://localhouse.dev)

*LocalStack for the Modern Lakehouse* — offline-first Rust tools for testing Databricks, Delta Lake, and Iceberg pipelines in CI with zero cloud credentials:

- [`zerobus-local`](https://zerobus.localhouse.dev) ([GitHub](https://github.com/david-engelmann/zerobus-local)) — Wire-compatible Databricks Zerobus Ingest daemon landing ACID Delta Lake tables.
- [`pipesql-rs`](https://pipesql.localhouse.dev) ([GitHub](https://github.com/david-engelmann/pipesql-rs)) — Databricks SQL &amp; GoogleSQL Pipe Syntax (`|>`) compiler, formatter, DataFusion runner &amp; live WASM playground.
- [`opensharing-rs`](https://opensharing.localhouse.dev) ([GitHub](https://github.com/david-engelmann/opensharing-rs)) — Native Rust OpenSharing v2 &amp; Delta Sharing server, async Arrow client, and CLI.
- [`lakewatch-local`](https://lakewatch.localhouse.dev) ([GitHub](https://github.com/david-engelmann/lakewatch-local)) — Offline Detection-as-Code runtime, Sigma compiler, and MITRE ATT&amp;CK/ATLAS analyzer.

---

<div align="center">
  <a href="https://github.com/david-engelmann/icegauge/blob/main/CONTRIBUTING.md">Contributing</a> &nbsp;&middot;&nbsp;
  <a href="https://github.com/david-engelmann/icegauge/blob/main/ROADMAP.md">Roadmap</a> &nbsp;&middot;&nbsp;
  <a href="https://github.com/david-engelmann/icegauge/blob/main/SECURITY.md">Security &amp; Scrubber Policy</a> &nbsp;&middot;&nbsp;
  <a href="https://github.com/david-engelmann/icegauge/blob/main/CODE_OF_CONDUCT.md">Code of Conduct</a> &nbsp;&middot;&nbsp;
  <a href="https://github.com/david-engelmann/icegauge/blob/main/CHANGELOG.md">Changelog</a>
  <br><br>
  <sub>MIT License &middot; Not affiliated with or endorsed by Databricks.</sub>
</div>

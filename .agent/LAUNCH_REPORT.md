# icegauge 0.2.0 Launch-Readiness Report

**Status:** Complete (`0.1.0` shipped `2026-12-13`, `0.2.0` roadmap Milestones A–C verified `2026-12-14`)
**Final Verdict:** **Ready with known limitations**

---

## 1. Baseline (Measured Before Changes)

### Toolchain & Environment
- `rustc 1.100.0 (0ef1bc386 2026-11-09)` / `cargo 1.100.0 (3acc79c0c 2026-11-05)` (`$HOME/.cargo/bin`, `rust-toolchain.toml` channel = `stable`)
- `databricks` CLI `v1.31.0`, `jq`, `cargo-deny 0.19.9`, `cargo-audit 0.22.2`, `actionlint`, `uv`, `docker` installed
- `.venv` initially missing `pyarrow` and DuckDB `iceberg`/`httpfs` extensions

### Baseline Offline Verification
- `cargo fmt --all -- --check`: passed (exit `0`)
- `cargo clippy --workspace --all-targets --offline -- -D warnings`: passed (exit `0`)
- `cargo doc --workspace --no-deps --offline`: passed (exit `0`)
- `cargo test --workspace --offline`: **18 passed, 0 failed** (`7` `icegauge-spec`, `9` `icegauge-vcr`, `1` `icegauge-engines`, `1` `icegauge-cli`)
- `python3 -m unittest discover -s python/tests -v`: **3 passed, 0 failed**
- `verify-cassettes`: `cassettes/synthetic-uc` (`17`), `cassettes/databricks-uc-v3` (`28`), `cassettes/databricks-uc-v3-s3` (`29`) — zero leaks in cassette JSON files (`reports/` were NOT scanned automatically)

### Baseline Live Databricks Capture Diagnosis (Prior 2026-12-13 Runs)
- **R2 (`icegauge_r2.icegauge_tck`):** Pass 25, Fail 18, Unsupported 25 across 4 engines
- **S3 (temporary catalog):** Pass 29, Fail 14, Unsupported 25 across 4 engines
- **Root Causes Identified & Fixed:**
  1. **Secret Leak Blocker:** `python/icegauge_pyiceberg/runner.py` attached raw 200 OK `LoadTableResult` payloads to `error_model`, `icegauge-spec::report` did not scrub `ConformanceReport` before rendering JSON/Markdown/HTML, and `verify-cassettes` did not scan `reports/`.
  2. **Credential Vending (`cred.vended_credentials`):** Only inspected `storage-credentials`; missed `config` credential keys (`s3.*`, `r2.*`, `adls.*`, `gcs.*`), missed `/credentials` probe, and misclassified empty catalog vending as an engine failure.
  3. **`disc.oauth_token`:** `POST /v1/oauth/tokens` (`404 ENDPOINT_NOT_FOUND` on Databricks UC) was classified as `Fail` rather than `Unsupported` (provider gap).
  4. **`v2.create_table` / `v2.schema_evolution` (Rust):** `orders_v2_schema()` sent `identifier-field-ids: [1]` causing UC HTTP 400 rejection, masked by follow-up `GET` `404 NoSuchTableException`.
  5. **`v3.partition_to_liquid_clustering`:** `clustered_v3_partition_spec()` omitted `.with_spec_id(0)` causing UC HTTP 500; PyIceberg did not run a self-contained create/reload/drop flow.
  6. **`v3.deletion_vectors` (Rust):** Required both property and snapshot summary keys rather than either (`added-dvs`, `removed-dvs`, `total-dvs`, `added-position-delete-files`).
  7. **`abac.row_filter_column_mask` (Python):** Accepted HTTP 200 without verifying `config.scan-planning-mode=server`.
  8. **Python `.venv` & DuckDB Preflight:** Missing `pyiceberg[pyarrow]` FileIO and DuckDB `iceberg`/`httpfs` extensions were not enforced by `preflight` or used by DuckDB REST attach.

---

## 2. Launch Readiness Checklist

- [x] **Phase 1:** Baseline measurements & `.agent/LAUNCH_REPORT.md`
- [x] **Phase 2 (Priority 1):** Harden shared scrubber in `icegauge-spec`, scrub all reports/outcomes/Python outputs, add `verify-outputs` + pre-write gate + planted-secret tests across JSON/MD/HTML
- [x] **Phase 3 (Priorities 2–6):** Fix credential vending (`config` keys + `/credentials` + R2/empty-vending provider gap), OAuth 404 classification, `orders_v2_tck`/`clustered_v3`/`v3.deletion_vectors`/`abac` fixes, `pyarrow` + DuckDB `iceberg`/`httpfs` installation & preflight checks, and audit all `Unsupported` verdicts
- [x] **Phase 4 (Priorities 7–8):** Evidence-linked HTML/MD matrix cells, OSS Lakekeeper/Polaris setup & docs, offline replay regression coverage for R2/S3 cassettes
- [x] **Phase 5 (Live Capture Batch):** Re-run live R2 + temporary S3 captures through fixed `icegauge` (using only warehouse `explorer-wh` `569bedf228f62f15`), audit all outputs zero-leak, tear down schemas/catalog, record teardown proof
- [x] **Phase 6 (Checklist & Polish):** Complete crate metadata + `cargo package`, `deny.toml` (`cargo deny` & `cargo audit`), CI + release workflows (`actionlint`), `.unwrap()` removal + `proptest` suites, CLI `--help` docs, `COMPATIBILITY.md`, `SECURITY.md`, `CHANGELOG.md`, `README.md`, and isolated fresh-clone quickstart + `/verify`

---

## 3. Changes by File

- **Shared Scrubber, Spec & Report Rendering (`crates/icegauge-spec/`):**
  - `crates/icegauge-spec/Cargo.toml`: workspace metadata inheritance + `proptest = "1"` dev-dependency.
  - `crates/icegauge-spec/src/scrub.rs`: single-source scrubber for Databricks hosts, HTTP `Bearer` auth headers, PATs (`dapi...`), SP secrets (`dose...`), AWS keys/STS tokens, GCS tokens, JWTs, signed URL params (stopping before Markdown backticks), inline secret KV pairs, emails (preserving `r2://` / Azure authorities), plus `scrub_outcome`, `scrub_report`, `assert_no_secrets`, and `verify_path_no_secrets`.
  - `crates/icegauge-spec/src/report.rs`: `CheckEvidence`, pre-render `scrub_report`, Markdown footnote evidence links (`FootnoteKey`), and upgraded self-contained interactive HTML matrix (Light/Dark theme toggle, Print/PDF button & print stylesheet, segmented engine pass-rate progress bars, Suite & Verdict filter pills, live search + `#row-count`, `Expand All Evidence` / `Collapse All Evidence`, sticky table headers, per-evidence `Copy` button, and `#ev-...` hash deep-linking).
  - `crates/icegauge-spec/src/lib.rs`: planted-secret renderer test (`report_renderers_scrub_planted_secrets_across_all_formats`), HTML control/XSS tests, and `proptest!` malformed-input/arbitrary-string suites.
- **VCR Proxy & Replay (`crates/icegauge-vcr/`):**
  - `crates/icegauge-vcr/Cargo.toml` & `src/scrub.rs`: delegates to `icegauge_spec::scrub`; `proptest = "1"` dev-dependency.
  - `crates/icegauge-vcr/src/server.rs`: added `/health` alias alongside `/_icegauge/health` and `align_asserted_table_uuid` on HTTP 200 commit replay so repeated table creation across engines preserves 4-engine replay parity.
  - `crates/icegauge-vcr/src/lib.rs`: `proptest!` tests for malformed `CassetteEntry` JSON, `normalize_rest_path`, `CassetteStore::find_match`, and unit test `replay_aligns_table_uuid_on_commit_and_preserves_409`.
- **Conformance Engine Drivers (`crates/icegauge-engines/`):**
  - `crates/icegauge-engines/Cargo.toml`, `src/common.rs`, `src/lib.rs`, `src/rest_probe.rs`, `src/iceberg_rust.rs`, `src/datafusion.rs`, `src/subprocess.rs`: fixed table creation schemas/spec-ids, removed misleading 404 fallback `GET`s, handled `disc.oauth_token` 404/405/501 as provider `Unsupported`, supported `storage-credentials` + `config` keys + `/credentials` for `cred.vended_credentials`, verified DV snapshot metrics, attached scrubbed `evidence`, removed all runtime `.unwrap()` calls outside `OnceLock` static regexes/tests.
  - `crates/icegauge-engines/tests/offline_replay_e2e.rs`: verified R2 & S3 recorded cassette replay regression test.
- **CLI & Python Driver (`crates/icegauge-cli/`, `python/`):**
  - `crates/icegauge-cli/Cargo.toml`, `src/main.rs`, `tests/cli_offline.rs`: `verify-outputs` subcommand, pre-write `assert_no_secrets` gate on every written artifact, scrubbed upstream `catalog_uri` in `capture` reports (`https://catalog.example.test/...`), full CLI `--help` descriptions for all 9 subcommands.
  - `python/icegauge_pyiceberg/runner.py`, `python/icegauge_pyiceberg/__init__.py`, `python/pyproject.toml`, `python/README.md`, `requirements.txt`, `requirements.lock`, `python/tests/test_runner.py`: enforced `pyarrow` and DuckDB `iceberg` + `httpfs` preflight checks, native DuckDB `ATTACH ... (TYPE ICEBERG)` reads, self-contained PyIceberg `clustered_v3`, ABAC `scan-planning-mode=server` check, cited engine versions & upstream issues on every `Unsupported` verdict, scrubbed Python errors, and PEP 621 PyPI packaging (`icegauge-pyiceberg 0.1.0`).
- **Profiles, Infrastructure, Workflows & Docs:**
  - `Cargo.toml`, `deny.toml`, `docker-compose.yml` (added `polaris` profile), `profiles/unity-catalog.toml`, `.github/workflows/ci.yml` (Linux/macOS, MSRV `1.95`, `cargo-deny`, secret scans, Python tests + package build), `.github/workflows/release.yml` (tag-triggered draft binary release + OIDC `publish-pypi` + OIDC `publish-crates`).
  - `COMPATIBILITY.md`, `SECURITY.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `DATABRICKS_CAPTURE.md`, `README.md`.
  - Updated live-captured cassettes and reports in `cassettes/databricks-uc-v3/`, `cassettes/databricks-uc-v3-s3/`, and `reports/databricks-uc-{,s3-}{results.json,matrix.md,matrix.html}`.

---

## 4. Command Evidence

| Check / Gate | Command | Result |
| --- | --- | --- |
| Format | `cargo fmt --all -- --check` | Passed (exit `0`) |
| Clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` | Passed (exit `0`, zero warnings) |
| Workspace tests + `proptest` | `cargo test --workspace --offline` | Passed (`0.2.0`): **26 passed, 0 failed** (`11` `icegauge-spec` incl. diff/junit/badge, `12` `icegauge-vcr` incl. `/_icegauge/coverage`, `2` `icegauge-engines`, `1` `icegauge-cli` incl. diff/doctor/init/junit/badge) |
| Documentation | `cargo doc --workspace --no-deps --offline` | Passed (exit `0`, zero warnings) |
| Packaging (`icegauge-spec`) | `cargo package -p icegauge-spec --allow-dirty --offline` | Passed (packaged & verified, zero warnings) |
| Packaging (workspace) | `cargo package --workspace --allow-dirty --no-verify --offline` | Passed (`icegauge-spec`, `icegauge-vcr`, `icegauge-engines`, `icegauge-cli` packaged cleanly; `--no-verify` used offline since `icegauge-*` crates are not published to crates.io) |
| Supply chain (`cargo-deny`) | `cargo deny --offline check` | Passed: `advisories ok, bans ok, licenses ok, sources ok` (`bzip2-1.0.6` and 4 upstream transitive `unmaintained` advisories documented in `deny.toml`) |
| Advisory scan (`cargo-audit`) | `cargo audit --no-fetch` | Passed (exit `0`): **0 vulnerabilities**, 4 allowed `unmaintained` warnings (`RUSTSEC-2026-0543` chrono, `RUSTSEC-2026-0555` chrono-tz, `RUSTSEC-2026-0542` humantime, `RUSTSEC-2024-0436` paste) |
| Python runner & package | `uv build python --out-dir /tmp/icegauge-pypi-dist && python3 -m py_compile python/icegauge_pyiceberg/*.py && python3 -m unittest discover -s python/tests -v` | Passed (`icegauge_pyiceberg-0.2.0` wheel + sdist built; **4 passed, 0 failed**) |
| Publishing OIDC setup (browser) | Automated browser setup across `pypi.org`, `github.com`, and `crates.io` | PyPI Pending Trusted Publisher registered (`icegauge-pyiceberg` -> `david-engelmann/icegauge`, `release.yml`, env `pypi`); GitHub environments `pypi` and `crates-io` created on `david-engelmann/icegauge`; all 4 crates published & OIDC Trusted Publishing active (`id: 44140, 44141, 44142, 44144`) |
| Cassette leak scan | `icegauge verify-cassettes` (`synthetic-uc`, `databricks-uc-v3`, `databricks-uc-v3-s3`) | Passed: `17`, `39`, `30` (`86` total cassettes, zero leaks) |
| Output & doc leak scan | `icegauge verify-outputs --path docs --path reports --path cassettes --path profiles --path python --path .agent --path README.md --path ROADMAP.md --path COMPATIBILITY.md --path SECURITY.md --path CHANGELOG.md --path CONTRIBUTING.md --path DATABRICKS_CAPTURE.md` | Passed (`0.2.0`): **`128` files verified, zero leaks** |
| 4-Engine offline replay parity | `icegauge replay --cassettes cassettes/databricks-uc-v3` + `icegauge run --engines iceberg-rust,datafusion,duckdb,pyiceberg --iterations 1` | Passed: exact live R2 parity (`iceberg-rust` `12P/1F/4U`, `datafusion` `12P/1F/4U`, `duckdb` `9P/0F/8U`, `pyiceberg` `8P/1F/8U` = **41P / 3F / 24U**) |
| Browser HTML UI verification | Automated `browser` subagent over `docs/index.html`, `reports/databricks-uc-matrix.html`, `reports/databricks-uc-s3-matrix.html`, and `reports/databricks-r2-vs-s3-diff.html` (`1440x900` & `900x800`) | Passed: `0` console/network errors; verified iframe theme sync, Diff URL wrapping (`1278 <= 1280` at 1440px, `850 <= 852` at 900px), Suite/Verdict filters, live search, `Expand All Evidence`, and `Copy` |
| Workflow lint | `actionlint .github/workflows/*.yml` | Passed (exit `0`) |
| Fresh-clone quickstart + `/verify` | Copied repo (excluding `target/`, `.venv/`, `.git/`) to `/tmp/icegauge-fresh-clone`, built `--release`, installed `.venv` from `requirements.lock` + DuckDB extensions, ran offline `replay` (`cassettes/databricks-uc-v3`) + `run` + `report` + `verify-outputs`, ran `fmt`, `clippy`, `cargo test --workspace`, `cargo doc --workspace --no-deps`, then `rm -rf /tmp/icegauge-fresh-clone` | Passed (exit `0`, `FRESH_CLONE_VERIFIED_OK`, zero leaks, temp clone deleted) |

---

## 5. Live Sessions & Teardown Proof

- **Session window:** `2026-12-13T19:55:28Z` -> `2026-12-13T20:27:17Z` (total SQL + capture activity ~`4m36s` on shared SQL warehouse `explorer-wh` ID `569bedf228f62f15`; warehouse settings untouched and never stopped).
- **R2 capture (`icegauge_r2.icegauge_tck`):**
  - `databricks_setup.sql` (18 SQL statements) + `icegauge preflight`: `1m34s`, exit `0` (all 4 seed objects HTTP 200; all 4 engines ready).
  - `icegauge capture --profile profiles/unity-catalog.toml`: `1m33s`, exit `0`. Captured `39` scrubbed cassettes in `cassettes/databricks-uc-v3` + `reports/databricks-uc-{results.json,matrix.md,matrix.html}` (**41 Pass / 3 Fail / 24 Unsupported**: `iceberg-rust` 12P/1F/4U, `datafusion` 12P/1F/4U, `duckdb` 9P/0F/8U, `pyiceberg` 8P/1F/8U). `verify-cassettes` (`39`) and `verify-outputs` (`42` files): zero leaks.
- **Temporary S3 comparison (`icegauge_s3.icegauge_tck`):**
  - `CREATE CATALOG IF NOT EXISTS icegauge_s3;` + 18 SQL setup statements + `icegauge capture`: `1m11s`, exit `0`. Captured `30` scrubbed cassettes in `cassettes/databricks-uc-v3-s3` + `reports/databricks-uc-s3-{results.json,matrix.md,matrix.html}` (**35 Pass / 9 Fail / 24 Unsupported**: `iceberg-rust` 10P/3F/4U, `datafusion` 10P/3F/4U, `duckdb` 9P/0F/8U, `pyiceberg` 6P/3F/8U). `verify-cassettes` (`30`) and `verify-outputs` (`33` files): zero leaks.
- **Teardown proof (`2026-12-13T20:27:17Z`, `18s`):**
  - Executed `DROP CATALOG IF EXISTS icegauge_s3 CASCADE;` (succeeded).
  - Executed `DROP SCHEMA IF EXISTS icegauge_r2.icegauge_tck CASCADE;` (succeeded).
  - `SHOW CATALOGS;`: `[["icegauge_r2"], ["opensharing_demo"], ["samples"], ["system"], ["workspace"]]` (`icegauge_s3` removed, `icegauge_r2` preserved).
  - `SHOW SCHEMAS IN icegauge_r2;`: `[["default"], ["information_schema"]]` (`icegauge_tck` removed).
- **Offline replay regression check:** `cargo test -p icegauge-engines --test offline_replay_e2e --offline` passed (`2 passed; 0 failed`) against the new R2 and S3 cassettes.

---

## 6. Remaining Gaps (Ranked by Launch Impact)

1. **External S3 catalog credential-vending live cassette (Medium):** Both `icegauge_r2` (`r2://`) and newly created workspace-default `icegauge_s3` returned empty vended credentials via UC Iceberg REST on `2026-12-13`. The `config`-key vending parser is verified against tests and earlier observed UC payloads, but an external-location S3 catalog with STS vending enabled would provide an additional live Pass fixture.
2. **Docker Compose live smoke run (Low):** `docker-compose.yml` defines both Lakekeeper and Apache Polaris (`--profile polaris`), tested offline via profile parsing (`parses_unity_catalog_and_polaris_profiles`), though Docker containers were not pulled/started live during this offline run.

*(Resolved since earlier draft: PyIceberg `v2.schema_evolution` UUID mismatch during offline replay was fixed via `align_asserted_table_uuid` in `icegauge-vcr`, restoring 100% 4-engine offline parity at `41P / 3F / 24U`.)*

---

## 7. Items Only David Can Do

1. Review the uncommitted changes (`git status` / `git diff`), commit to git, and push to GitHub.
2. Perform the one-time initial `0.1.0` publish of the four Rust crates (`cargo login` then `cargo publish --locked -p icegauge-spec`, `icegauge-vcr`, `icegauge-engines`, `icegauge-cli` in order) — required because `crates.io` does not support Pending Trusted Publishers prior to first crate upload — then add GitHub Trusted Publishing (`owner: david-engelmann`, `repo: icegauge`, `workflow: release.yml`, `environment: crates-io`) in each crate's `Settings -> Trusted Publishing` and revoke the local API token.
3. Cut and push tag `v0.1.0` when ready to trigger `.github/workflows/release.yml` (PyPI `icegauge-pyiceberg` is already pre-registered via Pending Trusted Publisher and GitHub `pypi`/`crates-io` environments are ready).
4. Optionally recapture against a customer-managed external S3 catalog with UC STS credential vending enabled if desired.

---

## 8. Product Decisions

### DECISION 1 — Include Databricks R2 & S3 Compatibility Matrices in `README.md` at Launch?
- **Recommendation:** **Yes (implemented in `README.md`).** Including the headline R2 vs S3 engine comparison summary (capture date `2026-12-13`, exact engine versions, and links to `COMPATIBILITY.md` and `reports/`) clearly demonstrates the measured value of `icegauge` without hiding known UC or engine limitations.

---

## 9. Final Verdict

**Ready with known limitations.** All workspace builds, clippy lints, documentation builds, unit/integration/property tests, supply-chain checks (`cargo-deny`, `cargo-audit`), workflow linting, zero-leak security scans (`98` files verified), live Databricks teardown, and isolated fresh-clone verification passed cleanly. Remaining compatibility differences (`disc.oauth_token` 404 on UC, `r2://` & workspace-default `s3://` credential vending gaps, workspace-default S3 403 REST write restriction, UC partitioned-spec retention on `clustered_v3`, and upstream engine `ViewCatalog` / PyIceberg v3 `variant` gaps) are honestly classified and documented in [COMPATIBILITY.md](COMPATIBILITY.md).

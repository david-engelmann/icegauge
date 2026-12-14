# icegauge Product Roadmap

`icegauge` is building the open, deterministic standard for verifying Apache Iceberg REST Catalog conformance and real-world engine compatibility (`iceberg-rust`, Apache DataFusion, DuckDB, PyIceberg) across Databricks Unity Catalog, Apache Polaris, Lakekeeper, AWS S3 Tables, Nessie, and Apache Gravitino.

---

## Milestone A — Polish, Live Dashboard & Frictionless Distribution (`v0.2.0`)

- [x] **GitHub Pages Matrix Portal (`docs/`):** Interactive static portal presenting live Databricks R2 (`41P/3F/24U`), S3 (`35P/9F/24U`), and R2-vs-S3 Diff reports with zero external JS/CSS dependencies and dark/light theme support.
- [x] **Prebuilt Binary Distribution (`cargo-binstall`):** `[package.metadata.binstall]` in `icegauge-cli` pointing directly to tagged GitHub Release `.tar.gz` archives (`x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin`).
- [x] **End-to-End OIDC Trusted Publishing:** Zero-secret `v*` tag releases to PyPI (`icegauge-pyiceberg`), `crates.io` (`icegauge-spec`, `icegauge-vcr`, `icegauge-engines`, `icegauge-cli`), and GitHub Releases + automated GitHub Pages deployment.

---

## Milestone B — CI/CD Ergonomics & Developer Tooling (`v0.2.0`)

- [x] **Regression & Matrix Diff (`icegauge diff`):** Compare any two JSON conformance reports (`--format markdown|html|json`) with status transition classification (`Regression`, `Fixed`, `Changed`, `Unchanged`, `Added`, `Removed`), `p50`/`p95` latency deltas, interactive HTML filtering, and `--fail-on-regression` exit code `2` gating.
- [x] **CI Native Outputs (`--format junit|badge`):** JUnit XML (`<testsuites>`/`<testsuite>`/`<testcase>`) for CI test tabs alongside self-contained SVG pass-rate badges.
- [x] **Self-Diagnostics & Profile Scaffolding (`icegauge doctor`, `icegauge init`):** One-command environment/driver/cassette diagnostics and ready-to-edit TOML templates across 6 catalog targets.
- [x] **Replay Coverage Accounting (`/_icegauge/coverage`, `--coverage-out`):** Real-time hit counts, unhit cassette IDs, and scrubbed unmatched request tracking during offline VCR replay.

---

## Milestone C — Multi-Catalog Profiles & Ecosystem Expansion (`v0.2.0`)

- [x] **Ready-to-Use Catalog Profiles:** Added `profiles/aws-s3-tables.toml`, `profiles/nessie.toml`, and `profiles/gravitino.toml` using safe `${ENV_VAR}` configuration alongside `unity-catalog.toml`, `lakekeeper.toml`, `local-polaris.toml`, and `synthetic-uc.toml`.
- [ ] **Live Community Fixture Captures (v0.2.x):** Scrubbed offline cassette suites captured against live Apache Polaris, Lakekeeper, Nessie, and AWS S3 Tables instances in Docker/CI.

---

## Milestone D — Deep Data-Plane & Extended Engine Adapters (`v0.3.0`)

- [ ] **Real Data-Plane Scan Verification:** Beyond REST metadata/table responses, verify actual Parquet, Iceberg v3 deletion-vector, row-lineage (`_row_id`), and `VARIANT` value round-trips across engines using vended credentials / local object stores (MinIO / R2).
- [ ] **Extended REST 1.8 & Security Probes:** Server-side scan planning (`planTableScan`), pagination cursor stress tests, and multi-table transaction commits (`POST /v1/{prefix}/transactions/commit`).
- [ ] **Additional Engine Drivers:** Adapter plugins for Apache Spark (`spark-sql`) and Trino (`trino-iceberg`) alongside Rust, DataFusion, DuckDB, and PyIceberg.

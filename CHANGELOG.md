# Changelog

All notable changes to `icegauge` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-13

### Added
- **`icegauge-spec`**: 17-check conformance registry across 5 suites (`discovery`, `v2-core`, `v3-uc`, `views-credentials`, `concurrency-abac`), TOML profile loader with `${ENV_VAR}` expansion, single-source regex/JSON secret scrubber (`scrub_text`, `scrub_json`, `scrub_report`, `assert_no_secrets`, `verify_path_no_secrets`), and JSON/Markdown/self-contained HTML compatibility matrix renderers with evidence-linked footnotes and interactive `<details>` panels.
- **`icegauge-vcr`**: Deterministic HTTP recording proxy (`record`), local offline replay server (`replay`), request/header/body specificity matcher, and automatic credential, token, JWT, pre-signed URL, email, and Databricks workspace hostname scrubbing.
- **`icegauge-engines`**: Native Rust drivers for `iceberg-rust 0.11.0` and `datafusion 54.2.0` (`iceberg-datafusion 0.11.0`), raw Iceberg REST HTTP probes, and subprocess runner for `duckdb 2.0.1` (`duckdb-iceberg` + `httpfs`) and `pyiceberg 0.12.0` (`pyiceberg[pyarrow]`) with pinned Python dependencies (`requirements.lock`) and environment preflight validation.
- **`icegauge-cli`**: Full CLI (`preflight`, `run`, `record`, `replay`, `report`, `capture`, `verify-cassettes`, `verify-outputs`, `checks`) enforcing pre-write secret scanning on all output files and documented exit codes.
- **Fixtures, Profiles & Docs**: Scrubbed offline cassette suites (`synthetic-uc`, `databricks-uc-v3` on external Cloudflare R2, and `databricks-uc-v3-s3` on workspace-default S3), OSS `docker-compose.yml` for Apache Polaris and Lakekeeper, `COMPATIBILITY.md`, `SECURITY.md`, `CONTRIBUTING.md`, `deny.toml`, and GitHub Actions CI & release workflows.

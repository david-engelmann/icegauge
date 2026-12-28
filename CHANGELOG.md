# Changelog

All notable changes to `icegauge` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.3] - 2026-12-28

### Changed
- Converted all image and repository links in `README.md` to absolute GitHub Pages / GitHub URLs so all four `crates.io` crate pages and `docs.rs` render the redesigned visual README, Retina screenshots, and SVG diagrams with zero broken relative paths.
- Upgraded `python/README.md` for the PyPI (`icegauge-pyiceberg`) project page with the hero banner, badges, live portal links, standalone probe examples, and CLI integration snippet.
- Updated `thiserror` (`2.0.21` → `2.0.27`) and `softprops/action-gh-release` (`v2` → `v3`).
- Synced `docs/index.html`, `docs/assets/terminal-demo.svg`, and `docs/assets/portal-moneyshot.png` to `v0.2.3`.

### Added
- Flagship redesigned `README.md` and interactive GitHub Pages portal (`docs/index.html`) featuring sticky navbar, install switcher, 4 stacked engine scorecards, IDE-framed 4-tab viewer (including CLI demo), downloadable JSON/Markdown/SVG artifacts, Retina screenshots (`portal-moneyshot.png`, `matrix-detail.png`, `diff-showcase.png`), and pure-SVG diagrams (`terminal-demo.svg`, `architecture.svg`).

## [0.2.2] - 2026-12-21

### Changed
- Published `homepage` (`https://david-engelmann.github.io/icegauge/`) across all four workspace crates on `crates.io` and added `Portal` URL to `icegauge-pyiceberg` on PyPI.
- Upgraded `toml` to `1.x` and updated patch dependencies (`tokio`, `tracing`, `tracing-subscriber`).
- Upgraded GitHub Actions workflows to Node 24 native versions (`actions/checkout@v7`, `actions/setup-python@v7`, `actions/upload-artifact@v7`, `actions/download-artifact@v8`, `actions/configure-pages@v6`, `actions/upload-pages-artifact@v5`, `actions/deploy-pages@v5`), added CI concurrency cancellation, and expanded CI `verify-outputs` scanning to cover `docs/`, `profiles/`, `ROADMAP.md`, and `CODE_OF_CONDUCT.md`.
- Configured `release.yml` to auto-publish tagged GitHub Releases (`draft: false`) for seamless `cargo-binstall` support and replaced the hard-coded `icegauge-release/0.1.0` User-Agent with `icegauge-release/${VERSION}`.

### Added
- Enhanced the GitHub Pages portal (`docs/index.html`) with Open Graph / Twitter social metadata, custom `social-preview.png` banner, inline SVG favicon, and one-click install command copy buttons.
- Added GitHub community health files (`CODE_OF_CONDUCT.md`, `.github/ISSUE_TEMPLATE/`, `.github/PULL_REQUEST_TEMPLATE.md`) reaching `100%` community profile health, plus grouped `.github/dependabot.yml` configuration ignoring pinned `datafusion` semver-major and `dtolnay/rust-toolchain` MSRV updates.

## [0.2.1] - 2026-12-14

### Fixed
- Embedded the six `icegauge init` profile templates directly in `icegauge-cli` (instead of relative `include_str!("../../../profiles/*.toml")`) so `cargo package` / `crates.io` tarball builds succeed standalone; verified all embedded templates match `profiles/*.toml` verbatim in offline CLI tests.

## [0.2.0] - 2026-12-14

### Added
- **Regression & Compatibility Diff (`icegauge diff` & `icegauge_spec::diff`):** Compare two JSON conformance reports (`markdown`, `html`, or `json`) with `Regression`, `Fixed`, `Changed`, `Added`, `Removed`, and `Unchanged` classification, `p50` latency deltas, interactive HTML filter pills, and `--fail-on-regression` exit code `2` gating.
- **CI Native Reporting (`--format junit|badge`):** Added `render_junit_report` (JUnit `<testsuites>` XML) and `render_badge_svg` (self-contained SVG status badge) for `icegauge run` and `icegauge report`, plus `.xml`/`.svg` secret scanning in `verify-outputs`.
- **Replay Coverage Telemetry (`/_icegauge/coverage` & `--coverage-out`):** Track per-cassette hit counts, unhit cassette IDs, and scrubbed unmatched request paths during offline replay.
- **Developer Tooling (`icegauge doctor`, `icegauge init` & `cargo-binstall`):** One-command offline engine/cassette diagnostics, TOML profile scaffolding across 6 catalog templates, and `[package.metadata.binstall]` release archive metadata.
- **Multi-Catalog Profiles & Roadmap:** Added `profiles/aws-s3-tables.toml`, `profiles/nessie.toml`, `profiles/gravitino.toml`, and `ROADMAP.md`.
- **GitHub Pages Portal (`docs/` & `.github/workflows/pages.yml`):** Live interactive compatibility portal showcasing Databricks R2, S3, and R2-vs-S3 Diff HTML matrices.

## [0.1.0] - 2026-12-13

### Added
- **`icegauge-spec`**: 17-check conformance registry across 5 suites (`discovery`, `v2-core`, `v3-uc`, `views-credentials`, `concurrency-abac`), TOML profile loader with `${ENV_VAR}` expansion, single-source regex/JSON secret scrubber (`scrub_text`, `scrub_json`, `scrub_report`, `assert_no_secrets`, `verify_path_no_secrets`), and JSON/Markdown/self-contained HTML compatibility matrix renderers with evidence-linked footnotes and interactive `<details>` panels.
- **`icegauge-vcr`**: Deterministic HTTP recording proxy (`record`), local offline replay server (`replay`), request/header/body specificity matcher, and automatic credential, token, JWT, pre-signed URL, email, and Databricks workspace hostname scrubbing.
- **`icegauge-engines`**: Native Rust drivers for `iceberg-rust 0.11.0` and `datafusion 54.2.0` (`iceberg-datafusion 0.11.0`), raw Iceberg REST HTTP probes, and subprocess runner for `duckdb 2.0.1` (`duckdb-iceberg` + `httpfs`) and `pyiceberg 0.12.0` (`pyiceberg[pyarrow]`) with pinned Python dependencies (`requirements.lock`) and environment preflight validation.
- **`icegauge-cli`**: Full CLI (`preflight`, `run`, `record`, `replay`, `report`, `capture`, `verify-cassettes`, `verify-outputs`, `checks`) enforcing pre-write secret scanning on all output files and documented exit codes.
- **Fixtures, Profiles & Docs**: Scrubbed offline cassette suites (`synthetic-uc`, `databricks-uc-v3` on external Cloudflare R2, and `databricks-uc-v3-s3` on workspace-default S3), OSS `docker-compose.yml` for Apache Polaris and Lakekeeper, `COMPATIBILITY.md`, `SECURITY.md`, `CONTRIBUTING.md`, `deny.toml`, and GitHub Actions CI & release workflows.

# icegauge

[![CI](https://github.com/david-engelmann/icegauge/actions/workflows/ci.yml/badge.svg)](https://github.com/david-engelmann/icegauge/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/icegauge-cli.svg)](https://crates.io/crates/icegauge-cli)
[![PyPI](https://img.shields.io/pypi/v/icegauge-pyiceberg.svg)](https://pypi.org/project/icegauge-pyiceberg/)
[![Compatibility Portal](https://img.shields.io/badge/Matrix-GitHub%20Pages-0969da)](https://david-engelmann.github.io/icegauge/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
![MSRV](https://img.shields.io/badge/Rust-1.95%2B-orange.svg)

`icegauge` is an executable multi-engine conformance suite, compatibility matrix generator, regression diff tool, and token-scrubbing VCR replay proxy for Apache Iceberg REST catalogs—built for engine maintainers, lakehouse platform engineers, and catalog authors testing `iceberg-rust`, Apache DataFusion, DuckDB, and PyIceberg against Databricks Unity Catalog (Managed Iceberg v3, External UC Views, ABAC, R2/S3 vending), Apache Polaris, Lakekeeper, AWS S3 Tables, Nessie, and Apache Gravitino.

Browse the live interactive matrix portal at **[david-engelmann.github.io/icegauge](https://david-engelmann.github.io/icegauge/)**.

```mermaid
flowchart LR
    Engines["icegauge-engines\n(iceberg-rust, DataFusion, DuckDB, PyIceberg)"] --> Proxy["icegauge-vcr\n(record / replay + secret scrubber)"]
    Proxy --> Catalog["Iceberg REST Catalog\n(Databricks UC / Lakekeeper / Polaris)"]
    Proxy --> Cassettes["cassettes/*\n(scrubbed offline replay)"]
    Engines --> Reports["icegauge-spec\n(Markdown / JSON / HTML matrix)"]
```

## Workspace Layout

- [`crates/icegauge-spec`](crates/icegauge-spec) — 17-check registry across 5 suites (`discovery`, `v2-core`, `v3-uc`, `views-credentials`, `concurrency-abac`), TOML profiles, shared secret scrubber (`scrub` / `verify_path_no_secrets`), and JSON/Markdown/self-contained HTML matrix renderers.
- [`crates/icegauge-vcr`](crates/icegauge-vcr) — Transparent HTTP recording proxy (`record`) and deterministic offline replay server (`replay`) with automatic credential, JWT, pre-signed URL, email, and workspace hostname scrubbing.
- [`crates/icegauge-engines`](crates/icegauge-engines) — Native Rust drivers (`iceberg-rust 0.11.0`, `datafusion 54.2.0` / `iceberg-datafusion 0.11.0`) plus subprocess adapters (`duckdb 2.0.1`, `pyiceberg 0.12.0`) in [`python/icegauge_pyiceberg/`](python/icegauge_pyiceberg/).
- [`crates/icegauge-cli`](crates/icegauge-cli) — `icegauge` CLI (`preflight`, `doctor`, `init`, `run`, `diff`, `record`, `replay`, `report`, `capture`, `verify-cassettes`, `verify-outputs`, `checks`).
- [`docs/`](docs/) — Self-contained GitHub Pages compatibility portal & live R2/S3/Diff HTML reports.
- [`cassettes/`](cassettes/) — Pre-scrubbed offline cassettes (`databricks-uc-v3`, `databricks-uc-v3-s3`, `synthetic-uc`) for `$0` replay and CI.

---

## Install & Quickstart (Offline Replay, $0 Cloud Spend)

### 1. Install or Build the CLI

Install a prebuilt release binary with [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall), compile from [crates.io](https://crates.io/crates/icegauge-cli), or build from source (Rust `1.95+`):

```bash
# Prebuilt binary (Linux x86_64, macOS arm64/x86_64)
cargo binstall icegauge-cli

# Or from crates.io
cargo install icegauge-cli --locked

# Or from a local checkout
cargo build --release --bin icegauge
./target/release/icegauge doctor
```

### 2. Optional: Python & DuckDB Runtimes

Native Rust engines (`iceberg-rust` and `datafusion`) work with zero extra runtime dependencies. To enable `pyiceberg` (`pyarrow` FileIO) and `duckdb` (`iceberg` + `httpfs` extensions):

```bash
pip install icegauge-pyiceberg
# Or from a local checkout using the pinned lockfile:
python3 -m venv .venv
source .venv/bin/activate
pip install -r python/icegauge_pyiceberg/requirements.lock

# Install DuckDB Iceberg + HTTPFS extensions once:
python3 -c "import duckdb; c = duckdb.connect(); c.execute('INSTALL iceberg; INSTALL httpfs;')"
```

If `.venv` or DuckDB extensions are incomplete, `icegauge doctor` and `icegauge preflight` report the exact missing package or extension and fix command.

### 3. Replay Live-Captured Databricks Cassettes Locally

Start the offline replay server using the scrubbed R2 capture (`39` cassettes):

```bash
./target/release/icegauge replay \
  --cassettes cassettes/databricks-uc-v3 \
  --listen 127.0.0.1:8181
```

In a second terminal, run all four engines against the local replay proxy using a synthetic `Bearer` auth value (`DATABRICKS_TOKEN=offline-replay`), generate reports, and scan outputs for leaks:

```bash
DATABRICKS_HOST=127.0.0.1:8181 DATABRICKS_TOKEN=offline-replay \
./target/release/icegauge run \
  --profile profiles/unity-catalog.toml \
  --catalog-uri http://127.0.0.1:8181 \
  --engines iceberg-rust,datafusion,duckdb,pyiceberg \
  --out results.json

./target/release/icegauge report --input results.json --format markdown --out matrix.md
./target/release/icegauge report --input results.json --format html --out matrix.html
./target/release/icegauge report --input results.json --format junit --out results.junit.xml
./target/release/icegauge report --input results.json --format badge --out badge.svg
./target/release/icegauge diff --baseline reports/databricks-uc-results.json --candidate results.json --format markdown --fail-on-regression
./target/release/icegauge verify-outputs --path results.json --path matrix.md --path matrix.html --path results.junit.xml --path badge.svg
```

Or inspect replay hit/miss coverage via `GET http://127.0.0.1:8181/_icegauge/coverage` (or pass `--coverage-out coverage.json` to `icegauge replay`).

---

## Run Without Databricks (Lakekeeper, Polaris, S3 Tables, Nessie, Gravitino)

`icegauge` ships Docker Compose definitions and catalog profiles under [`profiles/`](profiles/) (`lakekeeper.toml`, `local-polaris.toml`, `aws-s3-tables.toml`, `nessie.toml`, `gravitino.toml`), or you can scaffold one with `icegauge init`:

```bash
# Scaffold a profile template
./target/release/icegauge init --template polaris --out my-polaris.toml

# Lakekeeper
docker compose up -d
./target/release/icegauge run --profile profiles/lakekeeper.toml --engines iceberg-rust,datafusion --format markdown

# Apache Polaris
docker compose --profile polaris up -d
./target/release/icegauge run --profile profiles/local-polaris.toml --engines iceberg-rust,datafusion --format markdown
```

---

## Measured Compatibility Matrix (Databricks UC, `2026-12-13`)

Captured live against Databricks Unity Catalog Iceberg REST across external Cloudflare R2 (`icegauge_r2`, `39` cassettes) and temporary workspace-default S3 (`icegauge_s3`, `30` cassettes). See [COMPATIBILITY.md](COMPATIBILITY.md) and [`reports/`](reports/) for every evidence footnote, request URI, `ErrorModel`, and interactive HTML matrix.

| Engine | Version | R2 (`icegauge_r2`) P / F / U | S3 (`icegauge_s3`) P / F / U | Key Behavior Notes |
| --- | --- | :---: | :---: | --- |
| `iceberg-rust` | `0.11.0` | **12 / 1 / 4** | **10 / 3 / 4** | Full Iceberg v3 metadata/DV/lineage/VARIANT; `ViewCatalog` absent ([apache/iceberg-rust#490](https://github.com/apache/iceberg-rust/issues/490)) |
| `datafusion` | `54.2.0` (`iceberg-datafusion 0.11.0`) | **12 / 1 / 4** | **10 / 3 / 4** | Passes v2/v3 reads & writes on R2; Spark SQL view resolution unsupported |
| `duckdb` | `2.0.1` (`iceberg` + `httpfs`) | **9 / 0 / 8** | **9 / 0 / 8** | Reads v2, v3 VARIANT & snapshots cleanly via `ATTACH`; REST DDL writes unsupported |
| `pyiceberg` | `0.12.0` (`pyarrow 26.0.1`) | **8 / 1 / 8** | **6 / 3 / 8** | Passes v2 CRUD, R2 `PyArrowFileIO`, ABAC probe; v3/`variant` unsupported ([apache/iceberg-python#1887](https://github.com/apache/iceberg-python/issues/1887)) |

---

## Known Limitations

- **UC OAuth endpoint:** Databricks UC does not expose deprecated `POST /v1/oauth/tokens` (`404 ENDPOINT_NOT_FOUND`); workspace OAuth M2M uses `/oidc/v1/token` or HTTP auth tokens (`profiles/unity-catalog.toml`). Classified as `UNSUPPORTED` (provider gap).
- **Credential vending (`cred.vended_credentials`):** On `r2://` external storage and newly created workspace-default `s3://` catalogs, UC Iceberg REST returned empty `storage-credentials`, empty `config` credential keys, and empty `/credentials`. Customer-managed external S3 catalogs with storage credentials configured vend STS keys via `config` (`s3.access-key-id`, `s3.secret-access-key`, `s3.session-token`, `client.region`), which `icegauge` accepts alongside `storage-credentials`.
- **Workspace-default S3 REST writes:** `v2.create_table` and `v2.schema_evolution` fail with `403 ForbiddenException` on workspace-default S3 (`icegauge_s3`) unless external-location write privileges are granted, whereas external R2 (`icegauge_r2`) permits REST table creation and evolution.
- **Liquid clustering translation (`v3.partition_to_liquid_clustering`):** UC accepts partitioned `POST /tables`, appends empty `spec-id: 1`, and sets `write.object-storage.partitioned-paths: "false"`, while leaving `default-spec-id: 0` partitioned (`format-version: 2`) without clustering properties.
- **External UC Views & PyIceberg v3:** `iceberg-rust 0.11.0`, `datafusion 54.2.0`, `duckdb 2.0.1`, and `pyiceberg 0.12.0` do not yet expose full Iceberg REST `ViewCatalog` APIs; `pyiceberg 0.12.0` rejects v3 `variant` columns during pydantic validation.

---

## Recording New Fixtures Safely

1. Provision scratch seed tables and configure environment variables (`DATABRICKS_HOST`, `DATABRICKS_TOKEN` — see [DATABRICKS_CAPTURE.md](DATABRICKS_CAPTURE.md)).
2. Verify dependencies and seed objects before recording:
   ```bash
   icegauge preflight --profile profiles/unity-catalog.toml
   ```
3. Capture all 4 engines in a single pass through the ephemeral scrubbing proxy:
   ```bash
   icegauge capture \
     --profile profiles/unity-catalog.toml \
     --out cassettes/my-catalog \
     --results-out reports/results.json \
     --markdown-out reports/matrix.md \
     --html-out reports/matrix.html
   ```
4. Audit every generated file (see [SECURITY.md](SECURITY.md) for what the scrubber removes):
   ```bash
   icegauge verify-cassettes --cassettes cassettes/my-catalog
   icegauge verify-outputs --path cassettes/my-catalog --path reports
   ```

---

## CLI Exit Codes

| Exit Code | Meaning |
| ---: | --- |
| `0` | Command succeeded (`--fail-on-error` passed all non-unsupported checks, zero secret leaks found). |
| `1` | Operational failure, failed `preflight` check, invalid profile/JSON, or leaked secret detected. |
| `2` | Invalid CLI arguments (`clap`) or one or more executed checks reported `FAIL` with `--fail-on-error`. |

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for development & OIDC release guidelines, [`ROADMAP.md`](ROADMAP.md) for upcoming `v0.2.x`/`v0.3.0` milestones, and [`CHANGELOG.md`](CHANGELOG.md) for release notes.

---

Not affiliated with or endorsed by Databricks.

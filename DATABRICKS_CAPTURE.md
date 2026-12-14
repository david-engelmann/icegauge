# Databricks Unity Catalog Live Capture Runbook (Credit-Minimized)

This runbook captures real, automatically scrubbed Databricks Unity Catalog Managed Iceberg v3 HTTP interactions for all 4 engines (`iceberg-rust`, `datafusion`, `duckdb`, `pyiceberg`) in **a single pass** and immediately tears everything down.

**Target total Databricks spend: ~$1–$3** (using a 2X-Small Serverless SQL Warehouse for ~1–2 minutes of initial DDL + final teardown, and `iterations = 1` over UC's serverless REST control plane).

---

## 1. Workspace Prerequisites

1. **Unity Catalog Metastore:** Ensure **External Data Access** is enabled (`Catalog Explorer -> Metastore -> External Data Access`).
2. **Compute (Setup & Teardown only):** Create or reuse a **2X-Small Serverless SQL Warehouse** with **Auto Stop = 1 minute** (or 5 minutes minimum).
3. **Authentication (Databricks Unity Catalog auth paths):**
   Note that Databricks Unity Catalog does **not** implement the deprecated Iceberg REST `POST /v1/oauth/tokens` endpoint (`disc.oauth_token` accurately reports `UNSUPPORTED`). Instead, export credentials for one of Databricks' supported auth paths:
   - **Short-lived PAT or CLI OAuth token (simplest for single-pass capture):** User Settings -> Developer -> Access Tokens (`lifetime = 1 day`), or `databricks auth token` via an OAuth profile.
   - **Workspace OAuth M2M Service Principal (`/oidc/v1/token`):** Create a Service Principal, grant `USE CATALOG`, `USE SCHEMA`, `CREATE TABLE`, `MODIFY`, `SELECT` (and `EXTERNAL USE SCHEMA`) on `icegauge_r2.icegauge_tck`, and generate an OAuth secret.

---

## 2. Create Seed Fixtures Once & Stop Compute

1. Open Databricks SQL Editor on your **2X-Small Serverless SQL Warehouse**.
2. Paste and run [`scripts/databricks_setup.sql`](scripts/databricks_setup.sql). This creates `icegauge_r2.icegauge_tck` plus:
   - `orders_v2` (Iceberg v2 table with 2 snapshots)
   - `events_v3_managed` (UC Managed Iceberg v3 with `VARIANT`, `CLUSTER BY (event_ts)`, deletion vectors, and row lineage)
   - `active_orders_view` (UC SQL view)
   - `abac_customers` (ABAC row-filter + column-mask test table)
3. **Immediately click Stop on the SQL Warehouse.** `icegauge` talks directly to the Unity Catalog Iceberg REST endpoint and does not require a running SQL Warehouse.

---

## 3. Export Local Environment Variables

Pick either PAT or OAuth M2M:

```bash
export DATABRICKS_HOST="<your-databricks-workspace-host>"

# Option A — PAT (quickest single-pass capture):
export DATABRICKS_TOKEN="dapi..."

# Option B — OAuth M2M Service Principal (also validates disc.oauth_token against UC):
export DATABRICKS_CLIENT_ID="<sp-application-id>"
export DATABRICKS_CLIENT_SECRET="<sp-oauth-secret>"
export DATABRICKS_OAUTH_TOKEN_URI="https://${DATABRICKS_HOST}/oidc/v1/token"
```

---

## 4. Run Read-Only Preflight (Zero Writes, Zero Compute)

Confirm auth, `/v1/config` prefix discovery, seed fixtures, and all 4 local engines (`iceberg-rust`, `datafusion`, `duckdb`, `pyiceberg`) **before** spending a single REST write call:

```bash
cargo run --release --bin icegauge -- preflight \
  --profile profiles/unity-catalog.toml
```

Wait for `preflight PASSED` (exit code `0`) before continuing. All `[FAIL]` items indicate a missing permission, env var, or `.venv` dependency you can fix locally for $0.

---

## 5. Single-Pass 4-Engine Capture (Cassettes + JSON + Markdown + HTML)

`icegauge capture` now defaults to `--engines iceberg-rust,datafusion,duckdb,pyiceberg --iterations 1` and can write every artifact in a single run through its token-scrubbing proxy (scratch tables `orders_v2_tck` and `clustered_v3` are dropped cleanly after use):

```bash
cargo run --release --bin icegauge -- capture \
  --profile profiles/unity-catalog.toml \
  --out cassettes/databricks-uc-v3 \
  --results-out reports/databricks-uc-results.json \
  --markdown-out reports/databricks-uc-matrix.md \
  --html-out reports/databricks-uc-matrix.html
```

*Tip: Omit `DATABRICKS_TOKEN` or run `disc.oauth_token` with Option B credentials if you want `02_post_oauth_tokens.json` captured live from `/oidc/v1/token`; note that client-side VCR proxy records `*/v1/oauth/tokens` calls targeting the catalog URI.*

---

## 6. Verify Scrubbing, Replay Offline & Teardown Immediately

1. Verify zero secret leaks in recorded cassettes **and** generated reports (`--path cassettes --path reports`):

```bash
cargo run --release --bin icegauge -- verify-cassettes \
  --cassettes cassettes/databricks-uc-v3
cargo run --release --bin icegauge -- verify-outputs \
  --path cassettes --path reports
```

2. Prove the captured cassettes replay deterministically offline (`$0` Databricks cost from this point onward!):

```bash
# Terminal 1
cargo run --release --bin icegauge -- replay \
  --cassettes cassettes/databricks-uc-v3 --listen 127.0.0.1:8181

# Terminal 2
cargo run --release --bin icegauge -- run \
  --profile profiles/synthetic-uc.toml \
  --engines iceberg-rust,datafusion,duckdb,pyiceberg \
  --iterations 1 \
  --format markdown
```

3. Tear down Databricks resources:
   - Run [`scripts/databricks_teardown.sql`](scripts/databricks_teardown.sql) in SQL Editor (`DROP SCHEMA IF EXISTS icegauge_r2.icegauge_tck CASCADE;`).
   - Stop/delete your Serverless SQL Warehouse.
   - Revoke/delete the temporary PAT or Service Principal secret and run `unset DATABRICKS_TOKEN DATABRICKS_CLIENT_SECRET`.

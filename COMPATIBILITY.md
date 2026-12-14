# Compatibility Matrix & Root-Cause Analysis

Measured compatibility of Apache Iceberg engines against **Databricks Unity Catalog Iceberg REST** (captured `2026-12-13` via `icegauge capture`, scrubbed and replayable offline from [`cassettes/`](cassettes/)).

- **Target A (Cloudflare R2 external location):** `icegauge_r2.icegauge_tck` (`39` scrubbed cassettes, [R2 Matrix](reports/databricks-uc-matrix.md), [HTML Report](reports/databricks-uc-matrix.html), [JSON](reports/databricks-uc-results.json))
- **Target B (Databricks workspace-default S3 catalog):** temporary `icegauge_s3.icegauge_tck` (`30` scrubbed cassettes, [S3 Matrix](reports/databricks-uc-s3-matrix.md), [HTML Report](reports/databricks-uc-s3-matrix.html), [JSON](reports/databricks-uc-s3-results.json))

---

## 1. Engine Summary (`2026-12-13`)

### External Cloudflare R2 (`icegauge_r2`) — Total: **41 Pass / 3 Fail / 24 Unsupported**

| Engine | Version | Pass | Fail | Unsupported | p50 (ms) | p95 (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `iceberg-rust` | `0.11.0` | 12 | 1 | 4 | 268.84 | 11746.92 |
| `datafusion` | `54.2.0` (`iceberg-datafusion 0.11.0`) | 12 | 1 | 4 | 193.32 | 11357.31 |
| `duckdb` | `2.0.1` | 9 | 0 | 8 | 153.44 | 314.12 |
| `pyiceberg` | `0.12.0` | 8 | 1 | 8 | 201.65 | 11759.48 |

### Workspace-Default S3 (`icegauge_s3`) — Total: **35 Pass / 9 Fail / 24 Unsupported**

| Engine | Version | Pass | Fail | Unsupported | p50 (ms) | p95 (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `iceberg-rust` | `0.11.0` | 10 | 3 | 4 | 253.79 | 703.40 |
| `datafusion` | `54.2.0` (`iceberg-datafusion 0.11.0`) | 10 | 3 | 4 | 149.57 | 1019.22 |
| `duckdb` | `2.0.1` | 9 | 0 | 8 | 180.49 | 491.66 |
| `pyiceberg` | `0.12.0` | 6 | 3 | 8 | 188.16 | 792.94 |

---

## 2. Detailed Comparison Across All 17 Checks

| Suite | Check | `iceberg-rust 0.11.0` | `datafusion 54.2.0` | `duckdb 2.0.1` | `pyiceberg 0.12.0` | Primary Category |
| --- | --- | --- | --- | --- | --- | --- |
| `discovery` | `disc.config` | PASS | PASS | PASS | PASS | Standard |
| `discovery` | `disc.oauth_token` | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | Databricks UC limitation |
| `discovery` | `disc.list_namespaces` | PASS | PASS | PASS | PASS | Standard |
| `v2-core` | `v2.create_table` | PASS (R2) / FAIL (S3) | PASS (R2) / FAIL (S3) | UNSUPPORTED | PASS (R2) / FAIL (S3) | UC default-storage ACL (S3) / DuckDB write DDL |
| `v2-core` | `v2.load_table` | PASS | PASS | PASS | PASS | Standard |
| `v2-core` | `v2.schema_evolution` | PASS (R2) / FAIL (S3) | PASS (R2) / FAIL (S3) | UNSUPPORTED | PASS (R2) / FAIL (S3) | UC default-storage ACL (S3) / DuckDB write DDL |
| `v2-core` | `v2.snapshot_history` | PASS | PASS | PASS | PASS | Standard |
| `v3-uc` | `v3.metadata_parse` | PASS | PASS | PASS | UNSUPPORTED | PyIceberg v3 / VARIANT parser |
| `v3-uc` | `v3.deletion_vectors` | PASS | PASS | PASS | UNSUPPORTED | PyIceberg v3 / VARIANT parser |
| `v3-uc` | `v3.row_lineage` | PASS | PASS | UNSUPPORTED | UNSUPPORTED | DuckDB & PyIceberg v3 gap |
| `v3-uc` | `v3.variant_type` | PASS | PASS | PASS | UNSUPPORTED | PyIceberg v3 parser |
| `v3-uc` | `v3.partition_to_liquid_clustering` | FAIL | FAIL | UNSUPPORTED | FAIL | Catalog vs spec translation |
| `views-credentials` | `views.list_and_load` | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | Upstream engine ViewCatalog API |
| `views-credentials` | `views.dialect_resolution` | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | Spark/UC view SQL dialect |
| `views-credentials` | `cred.vended_credentials` | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | Databricks UC Iceberg REST vending gap |
| `concurrency-abac` | `conc.optimistic_conflict` | PASS | PASS | PASS | PASS | Standard HTTP 409 |
| `concurrency-abac` | `abac.row_filter_column_mask` | PASS | PASS | PASS | PASS | Server-side scan planning (`scan-planning-mode=server`) |

---

## 3. Root Causes of Every Difference

### A. Databricks Unity Catalog Limitations & Storage Differences

1. **`disc.oauth_token` (UNSUPPORTED across all 4 engines):**
   - `POST /api/2.1/unity-catalog/iceberg-rest/v1/oauth/tokens` returns HTTP `404 ENDPOINT_NOT_FOUND`.
   - Unity Catalog does not implement the deprecated Iceberg REST `/v1/oauth/tokens` route. Workspace OAuth M2M lives at `/oidc/v1/token`, alongside PAT or OAuth access tokens (see [Databricks OAuth M2M docs](https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)).
2. **`cred.vended_credentials` on `r2://` and workspace-default `s3://` (UNSUPPORTED across all 4 engines):**
   - Requests sent with `X-Iceberg-Access-Delegation: vended-credentials` to `GET .../tables/orders_v2` and `/credentials` returned HTTP `200` with empty `storage-credentials: []` and empty `config` credential keys in both `icegauge_r2` (`r2://...`) and temporary workspace-default `icegauge_s3` (`s3://...`).
   - Note: `icegauge` accepts both Iceberg REST `storage-credentials` and UC `config` keys (`s3.access-key-id`, `s3.secret-access-key`, `s3.session-token`, `client.region`, `adls.sas-token`, `gcs.oauth2.token`), and reports which mechanism a catalog used. When a catalog returns zero credentials in both `storage-credentials`, `config`, and `/credentials`, `icegauge` records an `UNSUPPORTED` provider gap rather than blaming client engines.
   - Note that Unity Catalog's separate native REST API (`/api/2.1/unity-catalog/temporary-table-credentials`) does return `r2_temp_credentials` for R2-backed tables, whereas UC's Iceberg REST endpoint did not emit `r2` or workspace-default `s3` credentials here.
   - Customer-managed external S3 locations with `EXTERNAL USE SCHEMA` / S3 storage credentials can vend STS keys via `config` (`s3.access-key-id`, `s3.secret-access-key`, `s3.session-token`).
3. **`v2.create_table` & `v2.schema_evolution` on `icegauge_s3` vs `icegauge_r2` (PASS on R2, FAIL on S3 for write engines):**
   - On `icegauge_r2` (external location `r2-databricks-explorer`), `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables` and subsequent schema evolution commits succeeded (`200 OK`) for `iceberg-rust`, `datafusion`, and `pyiceberg`.
   - On temporary workspace-default `icegauge_s3`, UC Iceberg REST returned HTTP `403 ForbiddenException: Not authorized to make this request.` on `POST .../tables` because workspace-default managed storage blocks external Iceberg REST writes without external-location privileges.
4. **`v3.partition_to_liquid_clustering` (FAIL for `iceberg-rust`, `datafusion`, `pyiceberg`):**
   - Sending `POST .../tables` (`clustered_v3`) with an explicit `partition-spec` (`spec-id: 0`, fields `region`, `event_date`) returns HTTP `200`, and reloading `clustered_v3` shows UC appended an empty `spec-id: 1` alongside `spec-id: 0` and set `write.object-storage.partitioned-paths: "false"`, but left `default-spec-id: 0` partitioned (`format-version: 2`) with no `clusteringColumns` / `clustering.columns` / `delta.feature.clustering` metadata properties.

### B. Upstream Engine Limitations (Verified Against Engine Versions)

Every `UNSUPPORTED` verdict caused by an upstream engine gap cites the engine version and tracking issue/doc:

- **`iceberg-rust 0.11.0`:**
  - `views.list_and_load`: UC Iceberg REST returned HTTP `200` for `active_orders_view`, but `iceberg-catalog-rest 0.11.0` lacks `ViewCatalog` client support ([`apache/iceberg-rust#490`](https://github.com/apache/iceberg-rust/issues/490)).
  - `views.dialect_resolution`: `iceberg-rust` is a catalog/table library without a SQL planner (out of scope for core crate).
- **`datafusion 54.2.0` (`iceberg-datafusion 0.11.0`):**
  - `views.list_and_load`: Lacks `ViewCatalog` integration (`iceberg-catalog-rest 0.11.0`, [`apache/iceberg-rust#490`](https://github.com/apache/iceberg-rust/issues/490)).
  - `views.dialect_resolution`: `datafusion` parses the view's `spark` SQL AST, but fails cross-catalog Spark dialect view planning because Iceberg views are not registered into DataFusion's catalog provider.
- **`duckdb 2.0.1` (`duckdb-iceberg` + `httpfs` extensions):**
  - `v2.create_table`, `v2.schema_evolution`, `v3.partition_to_liquid_clustering`: `duckdb-iceberg` 2.0.1 REST catalog extension supports REST catalog attach (`ATTACH ... (TYPE ICEBERG)`), metadata inspection (`DESCRIBE`, `iceberg_snapshots()`), and `VARIANT` schema display on both v2 and v3 tables, but does not support external REST DDL `CREATE TABLE` / `ALTER TABLE` schema evolution ([DuckDB Iceberg REST docs](https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)).
  - `v3.row_lineage`: DuckDB 2.0.1 does not yet expose Iceberg v3 `_row_id` / `_last_updated_sequence_number` lineage columns ([DuckDB Iceberg overview](https://duckdb.org/docs/stable/core_extensions/iceberg/overview)).
  - `views.list_and_load`: DuckDB does not register Iceberg REST Views via `ATTACH ... (TYPE ICEBERG)` ([DuckDB Iceberg REST docs](https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)).
  - `views.dialect_resolution`: Fetched UC Spark SQL representation fails execution inside DuckDB (`Catalog Error: Table ... does not exist` for UC three-part Spark table references).
- **`pyiceberg 0.12.0` (with `pyarrow==26.0.1`):**
  - `v3.metadata_parse`, `v3.deletion_vectors`, `v3.row_lineage`, `v3.variant_type`: `pyiceberg 0.12.0` pydantic `TableResponse` rejects `format-version: 3` schemas containing `variant` (`Value error, Unsupported field type: 'variant'`, [`apache/iceberg-python#1887`](https://github.com/apache/iceberg-python/issues/1887)). Note: `pyiceberg` handles `r2://` via `PyArrowFileIO` fallback (with a scheme warning) when `pyiceberg[pyarrow]` is installed.
  - `views.list_and_load`, `views.dialect_resolution`: `pyiceberg 0.12.0` lacks the Iceberg REST View catalog API ([`apache/iceberg-python#972`](https://github.com/apache/iceberg-python/issues/972)).

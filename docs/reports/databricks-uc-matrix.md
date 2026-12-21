# icegauge Compatibility Matrix

- **Profile:** `unity-catalog` (`warehouse=icegauge_r2`, `namespace=icegauge_tck`)
- **Catalog URI:** `https://catalog.example.test/api/2.1/unity-catalog/iceberg-rest`
- **Generated At:** `2026-12-13T20:00:26.015826+00:00`

## Engine Summary

| Engine | Version | Available | Pass | Fail | Unsupported | Skipped | p50 (ms) | p95 (ms) |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `iceberg-rust` | `0.11.0` | yes | 12 | 1 | 4 | 0 | 268.84 | 11746.92 |
| `datafusion` | `54.2.0 (iceberg-datafusion 0.11.0)` | yes | 12 | 1 | 4 | 0 | 193.32 | 11357.31 |
| `duckdb` | `2.0.1` | yes | 9 | 0 | 8 | 0 | 153.44 | 314.12 |
| `pyiceberg` | `0.12.0` | yes | 8 | 1 | 8 | 0 | 201.65 | 11759.48 |

## Conformance Matrix

| Suite | Check | Description | `iceberg-rust` | `datafusion` | `duckdb` | `pyiceberg` |
| --- | --- | --- | --- | --- | --- | --- |
| discovery | `disc.config` | REST /v1/config discovery | PASS (416.11/416.11 ms) | PASS (624.98/624.98 ms) | PASS (207.85/207.85 ms) [^1] | PASS (147.91/147.91 ms) [^2] |
| discovery | `disc.oauth_token` | OAuth2 token exchange | UNSUPPORTED (130.53/130.53 ms) [^3] | UNSUPPORTED (123.88/123.88 ms) [^4] | UNSUPPORTED (131.27/131.27 ms) [^5] | UNSUPPORTED (113.29/113.29 ms) [^6] |
| discovery | `disc.list_namespaces` | List & load namespaces | PASS (397.01/397.01 ms) | PASS (0.05/0.05 ms) | PASS (188.82/188.82 ms) [^7] | PASS (129.43/129.43 ms) [^8] |
| v2-core | `v2.create_table` | Create Iceberg v2 table | PASS (4776.58/4776.58 ms) [^9] | PASS (4451.15/4451.15 ms) [^10] | UNSUPPORTED (0.01/0.01 ms) [^11] | PASS (5741.93/5741.93 ms) [^12] |
| v2-core | `v2.load_table` | Load v2 table & list tables | PASS (421.65/421.65 ms) | PASS (376.14/376.14 ms) | PASS (179.73/179.73 ms) [^13] | PASS (250.49/250.49 ms) [^14] |
| v2-core | `v2.schema_evolution` | v2 schema evolution commit | PASS (11746.92/11746.92 ms) [^15] | PASS (11357.31/11357.31 ms) [^16] | UNSUPPORTED (0.01/0.01 ms) [^17] | PASS (11759.48/11759.48 ms) [^18] |
| v2-core | `v2.snapshot_history` | v2 snapshot & manifest history | PASS (167.63/167.63 ms) | PASS (193.32/193.32 ms) | PASS (153.44/153.44 ms) [^19] | PASS (226.44/226.44 ms) [^20] |
| v3-uc | `v3.metadata_parse` | Format v3 metadata load | PASS (202.70/202.70 ms) | PASS (0.63/0.63 ms) | PASS (174.32/174.32 ms) [^21] | UNSUPPORTED (203.87/203.87 ms) [^22] |
| v3-uc | `v3.deletion_vectors` | v3 deletion vectors capability | PASS (174.25/174.25 ms) [^23] | PASS (189.49/189.49 ms) | PASS (294.43/294.43 ms) [^24] | UNSUPPORTED (201.65/201.65 ms) [^25] |
| v3-uc | `v3.row_lineage` | v3 row lineage tracking | PASS (182.29/182.29 ms) | PASS (181.85/181.85 ms) | UNSUPPORTED (0.01/0.01 ms) [^26] | UNSUPPORTED (204.22/204.22 ms) [^27] |
| v3-uc | `v3.variant_type` | v3 VARIANT column support | PASS (165.16/165.16 ms) | PASS (4.62/4.62 ms) | PASS (137.83/137.83 ms) [^28] | UNSUPPORTED (197.60/197.60 ms) [^29] |
| v3-uc | `v3.partition_to_liquid_clustering` | Partition-to-liquid-clustering translation | FAIL (5143.07/5143.07 ms) [^30] | FAIL (5059.70/5059.70 ms) [^31] | UNSUPPORTED (0.01/0.01 ms) [^32] | FAIL (6042.45/6042.45 ms) [^33] |
| views-credentials | `views.list_and_load` | External UC views list & load | UNSUPPORTED (268.84/268.84 ms) [^34] | UNSUPPORTED (280.44/280.44 ms) [^35] | UNSUPPORTED (148.98/148.98 ms) [^36] | UNSUPPORTED (156.12/156.12 ms) [^37] |
| views-credentials | `views.dialect_resolution` | UC view SQL dialect resolution | UNSUPPORTED (0.00/0.00 ms) [^38] | UNSUPPORTED (154.40/154.40 ms) [^39] | UNSUPPORTED (156.76/156.76 ms) [^40] | UNSUPPORTED (152.07/152.07 ms) [^37] |
| views-credentials | `cred.vended_credentials` | Vended credentials delegation | UNSUPPORTED (542.58/542.58 ms) [^41] | UNSUPPORTED (502.05/502.05 ms) [^42] | UNSUPPORTED (314.12/314.12 ms) [^43] | UNSUPPORTED (318.80/318.80 ms) [^44] |
| concurrency-abac | `conc.optimistic_conflict` | Optimistic commit conflict (409) | PASS (150.03/150.03 ms) [^45] | PASS (151.00/151.00 ms) [^46] | PASS (129.60/129.60 ms) [^47] | PASS (161.68/161.68 ms) [^48] |
| concurrency-abac | `abac.row_filter_column_mask` | ABAC row-filter / column-mask probe | PASS (421.06/421.06 ms) [^49] | PASS (403.84/403.84 ms) [^50] | PASS (177.35/177.35 ms) [^51] | PASS (193.95/193.95 ms) [^52] |

## Error & Diagnostic Footnotes

[^1]: **`duckdb` / `disc.config`** (`PASS` v`2.0.1`, `discovery`) — HTTP 200
    - `request`: `GET /v1/config?warehouse=icegauge_r2`
    - `response`: `GET /v1/config?warehouse=icegauge_r2 HTTP 200 (attached iccat)`
    - `notes`: GET /v1/config?warehouse=icegauge_r2 HTTP 200 (attached iccat)
[^2]: **`pyiceberg` / `disc.config`** (`PASS` v`0.12.0`, `discovery`) — HTTP 200
    - `request`: `GET /v1/config?warehouse=icegauge_r2`
    - `response`: `GET /v1/config?warehouse=icegauge_r2 HTTP 200`
    - `notes`: GET /v1/config?warehouse=icegauge_r2 HTTP 200
[^3]: **`iceberg-rust` / `disc.oauth_token`** (`UNSUPPORTED` v`0.11.0`, `discovery`) — HTTP 404
    - `request`: `POST /v1/oauth/tokens`
    - `response`: `Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported`
    - `ErrorModel`: `{"error":{"code":404,"message":"{\"details\":[{\"@type\":\"type.googleapis.com/google.rpc.RequestInfo\",\"request_id\":\"5975301d-3c17-4e4e-80b3-91ace36af6ba\",\"serving_data\":\"\"}],\"error_code\":\"ENDPOINT_NOT_FOUND\",\"message\":\"No API found for 'POST /unity-catalog/iceberg-rest/v1/oauth/tokens'\"}","type":"HttpError"}}`
    - `stderr`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — see https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `notes`: Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported
[^4]: **`datafusion` / `disc.oauth_token`** (`UNSUPPORTED` v`54.2.0 (iceberg-datafusion 0.11.0)`, `discovery`) — HTTP 404
    - `request`: `POST /v1/oauth/tokens`
    - `response`: `Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported`
    - `ErrorModel`: `{"error":{"code":404,"message":"{\"details\":[{\"@type\":\"type.googleapis.com/google.rpc.RequestInfo\",\"request_id\":\"f291b872-6f7e-4ed2-9f54-4ebac2296431\",\"serving_data\":\"\"}],\"error_code\":\"ENDPOINT_NOT_FOUND\",\"message\":\"No API found for 'POST /unity-catalog/iceberg-rest/v1/oauth/tokens'\"}","type":"HttpError"}}`
    - `stderr`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — see https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `notes`: Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported
[^5]: **`duckdb` / `disc.oauth_token`** (`UNSUPPORTED` v`2.0.1`, `discovery`) — HTTP 404
    - `request`: `POST /v1/oauth/tokens`
    - `response`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `ErrorModel`: `{"details":[{"@type":"type.googleapis.com/google.rpc.RequestInfo","request_id":"e5cdc272-3683-4aa8-b31e-e760fbde3e1f","serving_data":""}],"error_code":"ENDPOINT_NOT_FOUND","message":"No API found for 'POST /unity-catalog/iceberg-rest/v1/oauth/tokens'"}`
    - `stderr`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `notes`: Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported
[^6]: **`pyiceberg` / `disc.oauth_token`** (`UNSUPPORTED` v`0.12.0`, `discovery`) — HTTP 404
    - `request`: `POST /v1/oauth/tokens`
    - `response`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `ErrorModel`: `{"details":[{"@type":"type.googleapis.com/google.rpc.RequestInfo","request_id":"632eef6a-a386-4e0c-9f0e-ef0c6732c6e6","serving_data":""}],"error_code":"ENDPOINT_NOT_FOUND","message":"No API found for 'POST /unity-catalog/iceberg-rest/v1/oauth/tokens'"}`
    - `stderr`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `notes`: Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported
[^7]: **`duckdb` / `disc.list_namespaces`** (`PASS` v`2.0.1`, `discovery`) — HTTP 200
    - `request`: `SELECT DISTINCT schema_name FROM duckdb_schemas() WHERE database_name = 'iccat'`
    - `response`: `` DuckDB 2.0.1 duckdb-iceberg resolved namespace `icegauge_tck` ``
    - `notes`: DuckDB 2.0.1 duckdb-iceberg resolved namespace `icegauge_tck`
[^8]: **`pyiceberg` / `disc.list_namespaces`** (`PASS` v`0.12.0`, `discovery`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces`
    - `response`: `listed 3 namespace(s) via pyiceberg`
    - `notes`: listed 3 namespace(s) via pyiceberg
[^9]: **`iceberg-rust` / `v2.create_table`** (`PASS` v`0.11.0`, `v2-core`) — HTTP 200
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables (orders_v2_tck)`
    - `response`: `Created FormatVersion::V2 scratch table orders_v2_tck`
    - `notes`: created and verified format-v2 scratch table orders_v2_tck
[^10]: **`datafusion` / `v2.create_table`** (`PASS` v`54.2.0 (iceberg-datafusion 0.11.0)`, `v2-core`) — HTTP 200
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables (orders_v2_tck)`
    - `response`: `Created orders_v2_tck and bound DataFusion table provider`
    - `notes`: created orders_v2_tck and bound IcebergStaticTableProvider
[^11]: **`duckdb` / `v2.create_table`** (`UNSUPPORTED` v`2.0.1`, `v2-core`) — HTTP n/a
    - `request`: `duckdb v2.create_table`
    - `response`: `duckdb 2.0.1 duckdb-iceberg REST DDL write support unimplemented for external create (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `stderr`: `duckdb 2.0.1 duckdb-iceberg REST DDL write support unimplemented for external create (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `notes`: Unsupported in duckdb 2.0.1
[^12]: **`pyiceberg` / `v2.create_table`** (`PASS` v`0.12.0`, `v2-core`) — HTTP 200
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables (orders_v2_tck)`
    - `response`: `created orders_v2_tck via pyiceberg`
    - `notes`: created orders_v2_tck via pyiceberg
[^13]: **`duckdb` / `v2.load_table`** (`PASS` v`2.0.1`, `v2-core`) — HTTP 200
    - `request`: `DESCRIBE iccat.icegauge_tck.orders_v2`
    - `response`: `DuckDB 2.0.1 loaded v2 table schema (4 columns)`
    - `notes`: DuckDB 2.0.1 loaded v2 table schema (4 columns)
[^14]: **`pyiceberg` / `v2.load_table`** (`PASS` v`0.12.0`, `v2-core`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `loaded v2 table via pyiceberg`
    - `notes`: loaded v2 table via pyiceberg
[^15]: **`iceberg-rust` / `v2.schema_evolution`** (`PASS` v`0.11.0`, `v2-core`) — HTTP 200
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2_tck (add-schema)`
    - `response`: `` Committed add-schema column `currency` ``
    - `notes`: committed add-schema with column `currency`
[^16]: **`datafusion` / `v2.schema_evolution`** (`PASS` v`54.2.0 (iceberg-datafusion 0.11.0)`, `v2-core`) — HTTP 200
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2_tck (add-schema)`
    - `response`: `` Committed add-schema column `currency` ``
    - `notes`: committed schema evolution for orders_v2_tck (`currency`)
[^17]: **`duckdb` / `v2.schema_evolution`** (`UNSUPPORTED` v`2.0.1`, `v2-core`) — HTTP n/a
    - `request`: `duckdb v2.schema_evolution`
    - `response`: `duckdb 2.0.1 duckdb-iceberg does not support ALTER TABLE schema evolution over REST (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `stderr`: `duckdb 2.0.1 duckdb-iceberg does not support ALTER TABLE schema evolution over REST (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `notes`: Unsupported in duckdb 2.0.1
[^18]: **`pyiceberg` / `v2.schema_evolution`** (`PASS` v`0.12.0`, `v2-core`) — HTTP 200
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2_tck (add-schema)`
    - `response`: `committed schema evolution on orders_v2_tck via pyiceberg`
    - `notes`: committed schema evolution on orders_v2_tck via pyiceberg
[^19]: **`duckdb` / `v2.snapshot_history`** (`PASS` v`2.0.1`, `v2-core`) — HTTP 200
    - `request`: `SELECT * FROM iceberg_snapshots(iccat.icegauge_tck.orders_v2)`
    - `response`: `DuckDB 2.0.1 iceberg_snapshots() read 2 snapshots`
    - `notes`: DuckDB 2.0.1 iceberg_snapshots() read 2 snapshots
[^20]: **`pyiceberg` / `v2.snapshot_history`** (`PASS` v`0.12.0`, `v2-core`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `verified 1 snapshot(s) via pyiceberg`
    - `notes`: verified 1 snapshot(s) via pyiceberg
[^21]: **`duckdb` / `v3.metadata_parse`** (`PASS` v`2.0.1`, `v3-uc`) — HTTP 200
    - `request`: `DESCRIBE iccat.icegauge_tck.events_v3_managed`
    - `response`: `DuckDB 2.0.1 parsed format-v3 table schema (3 columns)`
    - `notes`: DuckDB 2.0.1 parsed format-v3 table schema (3 columns)
[^22]: **`pyiceberg` / `v3.metadata_parse`** (`UNSUPPORTED` v`0.12.0`, `v3-uc`) — HTTP n/a
    - `request`: `pyiceberg v3.metadata_parse`
    - `response`: `pyiceberg 0.12.0 v3 metadata/VARIANT unsupported (https://github.com/apache/iceberg-python/issues/1887): 1 validation error for TableResponse metadata.3.schemas.0.fields.2.type Value error, Unsupported field type: 'va...`
    - `stderr`: `pyiceberg 0.12.0 v3 metadata/VARIANT unsupported (https://github.com/apache/iceberg-python/issues/1887): 1 validation error for TableResponse metadata.3.schemas.0.fields.2.type Value error, Unsupported field type: 'va...`
    - `notes`: PyIceberg 0.12.0 lacks Iceberg v3 / VARIANT schema parser support
[^23]: **`iceberg-rust` / `v3.deletion_vectors`** (`PASS` v`0.11.0`, `v3-uc`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/events_v3_managed`
    - `response`: `parsed v3 snapshot deletion-vector summary metrics (added-dvs/removed-dvs)`
    - `notes`: parsed v3 snapshot deletion-vector summary metrics (added-dvs/removed-dvs)
[^24]: **`duckdb` / `v3.deletion_vectors`** (`PASS` v`2.0.1`, `v3-uc`) — HTTP 200
    - `request`: `SELECT * FROM iceberg_snapshots(iccat.icegauge_tck.events_v3_managed)`
    - `response`: `DuckDB 2.0.1 loaded v3 DV-enabled table snapshots (3 snapshots)`
    - `notes`: DuckDB 2.0.1 loaded v3 DV-enabled table snapshots (3 snapshots)
[^25]: **`pyiceberg` / `v3.deletion_vectors`** (`UNSUPPORTED` v`0.12.0`, `v3-uc`) — HTTP n/a
    - `request`: `pyiceberg v3.deletion_vectors`
    - `response`: `pyiceberg 0.12.0 v3 metadata/VARIANT unsupported (https://github.com/apache/iceberg-python/issues/1887): 1 validation error for TableResponse metadata.3.schemas.0.fields.2.type Value error, Unsupported field type: 'va...`
    - `stderr`: `pyiceberg 0.12.0 v3 metadata/VARIANT unsupported (https://github.com/apache/iceberg-python/issues/1887): 1 validation error for TableResponse metadata.3.schemas.0.fields.2.type Value error, Unsupported field type: 'va...`
    - `notes`: PyIceberg 0.12.0 lacks Iceberg v3 / VARIANT schema parser support
[^26]: **`duckdb` / `v3.row_lineage`** (`UNSUPPORTED` v`2.0.1`, `v3-uc`) — HTTP n/a
    - `request`: `duckdb v3.row_lineage`
    - `response`: `duckdb 2.0.1 does not expose Iceberg v3 row-lineage metadata columns (https://duckdb.org/docs/stable/core_extensions/iceberg/overview)`
    - `stderr`: `duckdb 2.0.1 does not expose Iceberg v3 row-lineage metadata columns (https://duckdb.org/docs/stable/core_extensions/iceberg/overview)`
    - `notes`: Unsupported in duckdb 2.0.1
[^27]: **`pyiceberg` / `v3.row_lineage`** (`UNSUPPORTED` v`0.12.0`, `v3-uc`) — HTTP n/a
    - `request`: `pyiceberg v3.row_lineage`
    - `response`: `pyiceberg 0.12.0 v3 metadata/VARIANT unsupported (https://github.com/apache/iceberg-python/issues/1887): 1 validation error for TableResponse metadata.3.schemas.0.fields.2.type Value error, Unsupported field type: 'va...`
    - `stderr`: `pyiceberg 0.12.0 v3 metadata/VARIANT unsupported (https://github.com/apache/iceberg-python/issues/1887): 1 validation error for TableResponse metadata.3.schemas.0.fields.2.type Value error, Unsupported field type: 'va...`
    - `notes`: PyIceberg 0.12.0 lacks Iceberg v3 / VARIANT schema parser support
[^28]: **`duckdb` / `v3.variant_type`** (`PASS` v`2.0.1`, `v3-uc`) — HTTP 200
    - `request`: `DESCRIBE iccat.icegauge_tck.events_v3_managed`
    - `response`: `DuckDB 2.0.1 resolved Iceberg v3 VARIANT column natively`
    - `notes`: DuckDB 2.0.1 resolved Iceberg v3 VARIANT column natively
[^29]: **`pyiceberg` / `v3.variant_type`** (`UNSUPPORTED` v`0.12.0`, `v3-uc`) — HTTP n/a
    - `request`: `pyiceberg v3.variant_type`
    - `response`: `pyiceberg 0.12.0 v3 metadata/VARIANT unsupported (https://github.com/apache/iceberg-python/issues/1887): 1 validation error for TableResponse metadata.3.schemas.0.fields.2.type Value error, Unsupported field type: 'va...`
    - `stderr`: `pyiceberg 0.12.0 v3 metadata/VARIANT unsupported (https://github.com/apache/iceberg-python/issues/1887): 1 validation error for TableResponse metadata.3.schemas.0.fields.2.type Value error, Unsupported field type: 'va...`
    - `notes`: PyIceberg 0.12.0 lacks Iceberg v3 / VARIANT schema parser support
[^30]: **`iceberg-rust` / `v3.partition_to_liquid_clustering`** (`FAIL` v`0.11.0`, `v3-uc`) — HTTP 200
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables (clustered_v3)`
    - `response`: `reloaded table did not show unpartitioned liquid clustering translation`
    - `stderr`: `reloaded table did not show unpartitioned liquid clustering translation`
[^31]: **`datafusion` / `v3.partition_to_liquid_clustering`** (`FAIL` v`54.2.0 (iceberg-datafusion 0.11.0)`, `v3-uc`) — HTTP 200
    - `stderr`: `clustered_v3 reload did not show liquid clustering properties`
[^32]: **`duckdb` / `v3.partition_to_liquid_clustering`** (`UNSUPPORTED` v`2.0.1`, `v3-uc`) — HTTP n/a
    - `request`: `duckdb v3.partition_to_liquid_clustering`
    - `response`: `duckdb 2.0.1 does not support Iceberg REST partitioned CREATE TABLE or liquid clustering (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `stderr`: `duckdb 2.0.1 does not support Iceberg REST partitioned CREATE TABLE or liquid clustering (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `notes`: Unsupported in duckdb 2.0.1
[^33]: **`pyiceberg` / `v3.partition_to_liquid_clustering`** (`FAIL` v`0.12.0`, `v3-uc`) — HTTP 200
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables (clustered_v3)`
    - `response`: `reloaded clustered_v3 did not show liquid clustering translation`
    - `stderr`: `reloaded clustered_v3 did not show liquid clustering translation`
[^34]: **`iceberg-rust` / `views.list_and_load`** (`UNSUPPORTED` v`0.11.0`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: `iceberg-catalog-rest 0.11.0 lacks ViewCatalog support (raw REST endpoint returned HTTP 200; upstream: https://github.com/apache/iceberg-rust/issues/490)`
    - `stderr`: `iceberg-catalog-rest 0.11.0 lacks ViewCatalog support (raw REST endpoint returned HTTP 200; upstream: https://github.com/apache/iceberg-rust/issues/490)`
    - `notes`: Catalog advertises External UC Views, but driver lacks ViewCatalog API (apache/iceberg-rust#490)
[^35]: **`datafusion` / `views.list_and_load`** (`UNSUPPORTED` v`54.2.0 (iceberg-datafusion 0.11.0)`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: `iceberg-datafusion 0.11.0 does not register Iceberg REST views (raw REST endpoint returned HTTP 200; upstream: https://github.com/apache/iceberg-rust/issues/490)`
    - `stderr`: `iceberg-datafusion 0.11.0 does not register Iceberg REST views (raw REST endpoint returned HTTP 200; upstream: https://github.com/apache/iceberg-rust/issues/490)`
    - `notes`: Catalog advertises External UC Views, but driver lacks ViewCatalog API (apache/iceberg-rust#490)
[^36]: **`duckdb` / `views.list_and_load`** (`UNSUPPORTED` v`2.0.1`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/views`
    - `response`: `duckdb 2.0.1 duckdb-iceberg does not register Iceberg REST views (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `stderr`: `duckdb 2.0.1 duckdb-iceberg does not register Iceberg REST views (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `notes`: Catalog returned HTTP 200, but duckdb 2.0.1 lacks Iceberg REST View support
[^37]: **`pyiceberg` / `views.list_and_load`** (`UNSUPPORTED` v`0.12.0`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: `pyiceberg 0.12.0 lacks Iceberg REST View catalog API (upstream: https://github.com/apache/iceberg-python/issues/972)`
    - `stderr`: `pyiceberg 0.12.0 lacks Iceberg REST View catalog API (upstream: https://github.com/apache/iceberg-python/issues/972)`
    - `notes`: pyiceberg 0.12.0 REST catalog view probe (views.list_and_load)
[^38]: **`iceberg-rust` / `views.dialect_resolution`** (`UNSUPPORTED` v`0.11.0`, `views-credentials`) — HTTP n/a
    - `request`: `N/A (library capability check)`
    - `response`: `No SQL parser/planner in iceberg crate`
    - `stderr`: `iceberg-rust 0.11.0 is a catalog/table library without a SQL dialect planner (https://github.com/apache/iceberg-rust)`
    - `notes`: SQL dialect resolution requires a query engine (out of scope for iceberg-rust core)
[^39]: **`datafusion` / `views.dialect_resolution`** (`UNSUPPORTED` v`54.2.0 (iceberg-datafusion 0.11.0)`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: ``iceberg-datafusion 54.2.0 (iceberg-datafusion 0.11.0) parsed `spark` SQL AST, but catalog-qualified view planning failed (upstream: https://github.com/apache/iceberg-rust/issues/490): Error during planning: table 'ice...``
    - `stderr`: ``iceberg-datafusion 54.2.0 (iceberg-datafusion 0.11.0) parsed `spark` SQL AST, but catalog-qualified view planning failed (upstream: https://github.com/apache/iceberg-rust/issues/490): Error during planning: table 'ice...``
    - `notes`: Spark/UC view SQL requires catalog-qualified view resolution not yet in iceberg-datafusion (apache/iceberg-rust#490)
[^40]: **`duckdb` / `views.dialect_resolution`** (`UNSUPPORTED` v`2.0.1`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: `DuckDB 2.0.1 SQL resolution failed (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs): Catalog Error: Table with name "icegauge_r2.icegauge_tck.orders_v2" does not exist because schema "ice...`
    - `stderr`: `DuckDB 2.0.1 SQL resolution failed (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs): Catalog Error: Table with name "icegauge_r2.icegauge_tck.orders_v2" does not exist because schema "ice...`
[^41]: **`iceberg-rust` / `cred.vended_credentials`** (`UNSUPPORTED` v`0.11.0`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2 [X-Iceberg-Access-Delegation: vended-credentials]`
    - `response`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `r2://` storage (Databricks UC Iceberg REST does not vend `r2` credentials here, whereas UC temporar...``
    - `stderr`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `r2://` storage (Databricks UC Iceberg REST does not vend `r2` credentials here, whereas UC temporar...``
    - `notes`: Catalog returned zero vended credentials for `r2://` storage
[^42]: **`datafusion` / `cred.vended_credentials`** (`UNSUPPORTED` v`54.2.0 (iceberg-datafusion 0.11.0)`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2 [X-Iceberg-Access-Delegation: vended-credentials]`
    - `response`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `r2://` storage (Databricks UC Iceberg REST does not vend `r2` credentials here, whereas UC temporar...``
    - `stderr`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `r2://` storage (Databricks UC Iceberg REST does not vend `r2` credentials here, whereas UC temporar...``
    - `notes`: Catalog returned zero vended credentials for `r2://` storage
[^43]: **`duckdb` / `cred.vended_credentials`** (`UNSUPPORTED` v`2.0.1`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2 [X-Iceberg-Access-Delegation: vended-credentials]`
    - `response`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `r2://` storage (Databricks UC Iceberg REST does not vend `r2` credentials here)``
    - `stderr`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `r2://` storage (Databricks UC Iceberg REST does not vend `r2` credentials here)``
    - `notes`: Catalog returned zero vended credentials for `r2://` storage
[^44]: **`pyiceberg` / `cred.vended_credentials`** (`UNSUPPORTED` v`0.12.0`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2 [X-Iceberg-Access-Delegation: vended-credentials]`
    - `response`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `r2://` storage (Databricks UC Iceberg REST does not vend `r2` credentials here)``
    - `stderr`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `r2://` storage (Databricks UC Iceberg REST does not vend `r2` credentials here)``
    - `notes`: Catalog returned zero vended credentials for `r2://` storage
[^45]: **`iceberg-rust` / `conc.optimistic_conflict`** (`PASS` v`0.11.0`, `concurrency-abac`) — HTTP 409
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `catalog enforced optimistic concurrency and surfaced 409 CommitFailedException`
    - `ErrorModel`: `{"error":{"code":409,"message":"Requirement failed: branch main has changed: expected id 999999 != 671442672318935851 (request_id: cedb03c0-07b6-4ff8-af3c-b84c7c287259)","type":"CommitFailedException"}}`
    - `notes`: catalog enforced optimistic concurrency and surfaced 409 CommitFailedException
[^46]: **`datafusion` / `conc.optimistic_conflict`** (`PASS` v`54.2.0 (iceberg-datafusion 0.11.0)`, `concurrency-abac`) — HTTP 409
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `catalog enforced optimistic concurrency and surfaced 409 CommitFailedException`
    - `ErrorModel`: `{"error":{"code":409,"message":"Requirement failed: branch main has changed: expected id 999999 != 671442672318935851 (request_id: 55e1a35c-c2f4-4124-913d-a52705a5063e)","type":"CommitFailedException"}}`
    - `notes`: catalog enforced optimistic concurrency and surfaced 409 CommitFailedException
[^47]: **`duckdb` / `conc.optimistic_conflict`** (`PASS` v`2.0.1`, `concurrency-abac`) — HTTP 409
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `catalog enforced optimistic concurrency (409 CommitFailedException)`
    - `ErrorModel`: `{"error":{"code":409,"message":"Requirement failed: branch main has changed: expected id 999999 != 671442672318935851 (request_id: d97d15c8-81d5-415b-a611-5ed889c2efcb)","type":"CommitFailedException"}}`
    - `notes`: catalog enforced optimistic concurrency (409 CommitFailedException)
[^48]: **`pyiceberg` / `conc.optimistic_conflict`** (`PASS` v`0.12.0`, `concurrency-abac`) — HTTP 409
    - `request`: `POST /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `catalog enforced optimistic concurrency (409 CommitFailedException)`
    - `ErrorModel`: `{"error":{"code":409,"message":"Requirement failed: branch main has changed: expected id 999999 != 671442672318935851 (request_id: f40a5e4b-d1c5-4a97-8562-f92a52b4980d)","type":"CommitFailedException"}}`
    - `notes`: catalog enforced optimistic concurrency (409 CommitFailedException)
[^49]: **`iceberg-rust` / `abac.row_filter_column_mask`** (`PASS` v`0.11.0`, `concurrency-abac`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/abac_customers`
    - `response`: `ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)`
    - `notes`: ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)
[^50]: **`datafusion` / `abac.row_filter_column_mask`** (`PASS` v`54.2.0 (iceberg-datafusion 0.11.0)`, `concurrency-abac`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/abac_customers`
    - `response`: `ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)`
    - `notes`: ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)
[^51]: **`duckdb` / `abac.row_filter_column_mask`** (`PASS` v`2.0.1`, `concurrency-abac`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/abac_customers`
    - `response`: `ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)`
    - `notes`: ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)
[^52]: **`pyiceberg` / `abac.row_filter_column_mask`** (`PASS` v`0.12.0`, `concurrency-abac`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_r2/namespaces/icegauge_tck/tables/abac_customers`
    - `response`: `ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)`
    - `notes`: ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)

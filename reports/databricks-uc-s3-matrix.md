# icegauge Compatibility Matrix

- **Profile:** `unity-catalog-s3` (`warehouse=icegauge_s3`, `namespace=icegauge_tck`)
- **Catalog URI:** `https://catalog.example.test/api/2.1/unity-catalog/iceberg-rest`
- **Generated At:** `2026-12-13T20:24:03.832398+00:00`

## Engine Summary

| Engine | Version | Available | Pass | Fail | Unsupported | Skipped | p50 (ms) | p95 (ms) |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `iceberg-rust` | `0.11.0` | yes | 10 | 3 | 4 | 0 | 253.79 | 703.40 |
| `datafusion` | `54.2.0 (iceberg-datafusion 0.11.0)` | yes | 10 | 3 | 4 | 0 | 149.57 | 1019.22 |
| `duckdb` | `2.0.1` | yes | 9 | 0 | 8 | 0 | 180.49 | 491.66 |
| `pyiceberg` | `0.12.0` | yes | 6 | 3 | 8 | 0 | 188.16 | 792.94 |

## Conformance Matrix

| Suite | Check | Description | `iceberg-rust` | `datafusion` | `duckdb` | `pyiceberg` |
| --- | --- | --- | --- | --- | --- | --- |
| discovery | `disc.config` | REST /v1/config discovery | PASS (285.46/285.46 ms) | PASS (1019.22/1019.22 ms) | PASS (152.88/152.88 ms) [^1] | PASS (140.32/140.32 ms) [^2] |
| discovery | `disc.oauth_token` | OAuth2 token exchange | UNSUPPORTED (118.92/118.92 ms) [^3] | UNSUPPORTED (106.42/106.42 ms) [^4] | UNSUPPORTED (111.02/111.02 ms) [^5] | UNSUPPORTED (108.25/108.25 ms) [^6] |
| discovery | `disc.list_namespaces` | List & load namespaces | PASS (419.75/419.75 ms) | PASS (4.60/4.60 ms) | PASS (151.78/151.78 ms) [^7] | PASS (147.01/147.01 ms) [^8] |
| v2-core | `v2.create_table` | Create Iceberg v2 table | FAIL (181.90/181.90 ms) [^9] | FAIL (131.88/131.88 ms) [^10] | UNSUPPORTED (0.01/0.01 ms) [^11] | FAIL (409.07/409.07 ms) [^12] |
| v2-core | `v2.load_table` | Load v2 table & list tables | PASS (453.97/453.97 ms) | PASS (149.57/149.57 ms) | PASS (315.21/315.21 ms) [^13] | PASS (792.94/792.94 ms) [^14] |
| v2-core | `v2.schema_evolution` | v2 schema evolution commit | FAIL (147.92/147.92 ms) [^15] | FAIL (129.67/129.67 ms) [^16] | UNSUPPORTED (0.01/0.01 ms) [^17] | FAIL (398.77/398.77 ms) [^18] |
| v2-core | `v2.snapshot_history` | v2 snapshot & manifest history | PASS (297.37/297.37 ms) | PASS (248.40/248.40 ms) | PASS (278.04/278.04 ms) [^19] | PASS (336.88/336.88 ms) [^20] |
| v3-uc | `v3.metadata_parse` | Format v3 metadata load | PASS (173.95/173.95 ms) | PASS (0.67/0.67 ms) | PASS (207.58/207.58 ms) [^21] | UNSUPPORTED (188.16/188.16 ms) [^22] |
| v3-uc | `v3.deletion_vectors` | v3 deletion vectors capability | PASS (372.45/372.45 ms) [^23] | PASS (176.08/176.08 ms) | PASS (325.63/325.63 ms) [^24] | UNSUPPORTED (191.03/191.03 ms) [^25] |
| v3-uc | `v3.row_lineage` | v3 row lineage tracking | PASS (172.60/172.60 ms) | PASS (178.83/178.83 ms) | UNSUPPORTED (0.01/0.01 ms) [^26] | UNSUPPORTED (169.44/169.44 ms) [^27] |
| v3-uc | `v3.variant_type` | v3 VARIANT column support | PASS (175.90/175.90 ms) | PASS (0.72/0.72 ms) | PASS (158.03/158.03 ms) [^28] | UNSUPPORTED (175.45/175.45 ms) [^29] |
| v3-uc | `v3.partition_to_liquid_clustering` | Partition-to-liquid-clustering translation | FAIL (127.47/127.47 ms) [^30] | FAIL (127.02/127.02 ms) [^31] | UNSUPPORTED (0.01/0.01 ms) [^32] | FAIL (432.07/432.07 ms) [^33] |
| views-credentials | `views.list_and_load` | External UC views list & load | UNSUPPORTED (253.79/253.79 ms) [^34] | UNSUPPORTED (263.73/263.73 ms) [^35] | UNSUPPORTED (203.04/203.04 ms) [^36] | UNSUPPORTED (130.33/130.33 ms) [^37] |
| views-credentials | `views.dialect_resolution` | UC view SQL dialect resolution | UNSUPPORTED (0.00/0.00 ms) [^38] | UNSUPPORTED (131.86/131.86 ms) [^39] | UNSUPPORTED (251.67/251.67 ms) [^40] | UNSUPPORTED (134.73/134.73 ms) [^37] |
| views-credentials | `cred.vended_credentials` | Vended credentials delegation | UNSUPPORTED (703.40/703.40 ms) [^41] | UNSUPPORTED (803.63/803.63 ms) [^42] | UNSUPPORTED (387.21/387.21 ms) [^43] | UNSUPPORTED (447.54/447.54 ms) [^44] |
| concurrency-abac | `conc.optimistic_conflict` | Optimistic commit conflict (409) | PASS (495.69/495.69 ms) [^45] | PASS (336.03/336.03 ms) [^46] | PASS (491.66/491.66 ms) [^47] | PASS (227.66/227.66 ms) [^48] |
| concurrency-abac | `abac.row_filter_column_mask` | ABAC row-filter / column-mask probe | PASS (493.63/493.63 ms) [^49] | PASS (340.30/340.30 ms) [^50] | PASS (180.49/180.49 ms) [^51] | PASS (174.58/174.58 ms) [^52] |

## Error & Diagnostic Footnotes

[^1]: **`duckdb` / `disc.config`** (`PASS` v`2.0.1`, `discovery`) — HTTP 200
    - `request`: `GET /v1/config?warehouse=icegauge_s3`
    - `response`: `GET /v1/config?warehouse=icegauge_s3 HTTP 200 (attached iccat)`
    - `notes`: GET /v1/config?warehouse=icegauge_s3 HTTP 200 (attached iccat)
[^2]: **`pyiceberg` / `disc.config`** (`PASS` v`0.12.0`, `discovery`) — HTTP 200
    - `request`: `GET /v1/config?warehouse=icegauge_s3`
    - `response`: `GET /v1/config?warehouse=icegauge_s3 HTTP 200`
    - `notes`: GET /v1/config?warehouse=icegauge_s3 HTTP 200
[^3]: **`iceberg-rust` / `disc.oauth_token`** (`UNSUPPORTED` v`0.11.0`, `discovery`) — HTTP 404
    - `request`: `POST /v1/oauth/tokens`
    - `response`: `Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported`
    - `ErrorModel`: `{"error":{"code":404,"message":"{\"details\":[{\"@type\":\"type.googleapis.com/google.rpc.RequestInfo\",\"request_id\":\"ff277645-52f8-4f81-a4df-013a27f98388\",\"serving_data\":\"\"}],\"error_code\":\"ENDPOINT_NOT_FOUND\",\"message\":\"No API found for 'POST /unity-catalog/iceberg-rest/v1/oauth/tokens'\"}","type":"HttpError"}}`
    - `stderr`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — see https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `notes`: Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported
[^4]: **`datafusion` / `disc.oauth_token`** (`UNSUPPORTED` v`54.2.0 (iceberg-datafusion 0.11.0)`, `discovery`) — HTTP 404
    - `request`: `POST /v1/oauth/tokens`
    - `response`: `Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported`
    - `ErrorModel`: `{"error":{"code":404,"message":"{\"details\":[{\"@type\":\"type.googleapis.com/google.rpc.RequestInfo\",\"request_id\":\"77aebf2c-e73d-47ed-988c-87ee7ce4edc1\",\"serving_data\":\"\"}],\"error_code\":\"ENDPOINT_NOT_FOUND\",\"message\":\"No API found for 'POST /unity-catalog/iceberg-rest/v1/oauth/tokens'\"}","type":"HttpError"}}`
    - `stderr`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — see https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `notes`: Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported
[^5]: **`duckdb` / `disc.oauth_token`** (`UNSUPPORTED` v`2.0.1`, `discovery`) — HTTP 404
    - `request`: `POST /v1/oauth/tokens`
    - `response`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `ErrorModel`: `{"details":[{"@type":"type.googleapis.com/google.rpc.RequestInfo","request_id":"83134052-0313-4ebe-a156-af9a9d963ac1","serving_data":""}],"error_code":"ENDPOINT_NOT_FOUND","message":"No API found for 'POST /unity-catalog/iceberg-rest/v1/oauth/tokens'"}`
    - `stderr`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `notes`: Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported
[^6]: **`pyiceberg` / `disc.oauth_token`** (`UNSUPPORTED` v`0.12.0`, `discovery`) — HTTP 404
    - `request`: `POST /v1/oauth/tokens`
    - `response`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `ErrorModel`: `{"details":[{"@type":"type.googleapis.com/google.rpc.RequestInfo","request_id":"eebca5f6-2b9f-4ccb-b465-05cd2e7a31b5","serving_data":""}],"error_code":"ENDPOINT_NOT_FOUND","message":"No API found for 'POST /unity-catalog/iceberg-rest/v1/oauth/tokens'"}`
    - `stderr`: `Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP 404; Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)`
    - `notes`: Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported
[^7]: **`duckdb` / `disc.list_namespaces`** (`PASS` v`2.0.1`, `discovery`) — HTTP 200
    - `request`: `SELECT DISTINCT schema_name FROM duckdb_schemas() WHERE database_name = 'iccat'`
    - `response`: `` DuckDB 2.0.1 duckdb-iceberg resolved namespace `icegauge_tck` ``
    - `notes`: DuckDB 2.0.1 duckdb-iceberg resolved namespace `icegauge_tck`
[^8]: **`pyiceberg` / `disc.list_namespaces`** (`PASS` v`0.12.0`, `discovery`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces`
    - `response`: `listed 3 namespace(s) via pyiceberg`
    - `notes`: listed 3 namespace(s) via pyiceberg
[^9]: **`iceberg-rust` / `v2.create_table`** (`FAIL` v`0.11.0`, `v2-core`) — HTTP n/a
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables (orders_v2_tck)`
    - `response`: `Unexpected: Received response with unexpected status code`
    - `stderr`: `Unexpected: Received response with unexpected status code`
[^10]: **`datafusion` / `v2.create_table`** (`FAIL` v`54.2.0 (iceberg-datafusion 0.11.0)`, `v2-core`) — HTTP n/a
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables (orders_v2_tck)`
    - `response`: `Unexpected: Received response with unexpected status code`
    - `stderr`: `Unexpected: Received response with unexpected status code`
[^11]: **`duckdb` / `v2.create_table`** (`UNSUPPORTED` v`2.0.1`, `v2-core`) — HTTP n/a
    - `request`: `duckdb v2.create_table`
    - `response`: `duckdb 2.0.1 duckdb-iceberg REST DDL write support unimplemented for external create (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `stderr`: `duckdb 2.0.1 duckdb-iceberg REST DDL write support unimplemented for external create (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `notes`: Unsupported in duckdb 2.0.1
[^12]: **`pyiceberg` / `v2.create_table`** (`FAIL` v`0.12.0`, `v2-core`) — HTTP n/a
    - `request`: `pyiceberg v2.create_table`
    - `response`: `ForbiddenException: Not authorized to make this request. (request_id: 63b69481-0b91-4d2a-a68c-a00114ebf478)`
    - `stderr`: `ForbiddenException: Not authorized to make this request. (request_id: 63b69481-0b91-4d2a-a68c-a00114ebf478)`
[^13]: **`duckdb` / `v2.load_table`** (`PASS` v`2.0.1`, `v2-core`) — HTTP 200
    - `request`: `DESCRIBE iccat.icegauge_tck.orders_v2`
    - `response`: `DuckDB 2.0.1 loaded v2 table schema (4 columns)`
    - `notes`: DuckDB 2.0.1 loaded v2 table schema (4 columns)
[^14]: **`pyiceberg` / `v2.load_table`** (`PASS` v`0.12.0`, `v2-core`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `loaded v2 table via pyiceberg`
    - `notes`: loaded v2 table via pyiceberg
[^15]: **`iceberg-rust` / `v2.schema_evolution`** (`FAIL` v`0.11.0`, `v2-core`) — HTTP n/a
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2_tck (add-schema)`
    - `response`: `Unexpected: Received response with unexpected status code`
    - `stderr`: `Unexpected: Received response with unexpected status code`
[^16]: **`datafusion` / `v2.schema_evolution`** (`FAIL` v`54.2.0 (iceberg-datafusion 0.11.0)`, `v2-core`) — HTTP n/a
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2_tck (add-schema)`
    - `response`: `Unexpected: Received response with unexpected status code`
    - `stderr`: `Unexpected: Received response with unexpected status code`
[^17]: **`duckdb` / `v2.schema_evolution`** (`UNSUPPORTED` v`2.0.1`, `v2-core`) — HTTP n/a
    - `request`: `duckdb v2.schema_evolution`
    - `response`: `duckdb 2.0.1 duckdb-iceberg does not support ALTER TABLE schema evolution over REST (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `stderr`: `duckdb 2.0.1 duckdb-iceberg does not support ALTER TABLE schema evolution over REST (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `notes`: Unsupported in duckdb 2.0.1
[^18]: **`pyiceberg` / `v2.schema_evolution`** (`FAIL` v`0.12.0`, `v2-core`) — HTTP n/a
    - `request`: `pyiceberg v2.schema_evolution`
    - `response`: `ForbiddenException: Not authorized to make this request. (request_id: d43e98f0-8892-491a-ac7c-032cf4b412a4)`
    - `stderr`: `ForbiddenException: Not authorized to make this request. (request_id: d43e98f0-8892-491a-ac7c-032cf4b412a4)`
[^19]: **`duckdb` / `v2.snapshot_history`** (`PASS` v`2.0.1`, `v2-core`) — HTTP 200
    - `request`: `SELECT * FROM iceberg_snapshots(iccat.icegauge_tck.orders_v2)`
    - `response`: `DuckDB 2.0.1 iceberg_snapshots() read 2 snapshots`
    - `notes`: DuckDB 2.0.1 iceberg_snapshots() read 2 snapshots
[^20]: **`pyiceberg` / `v2.snapshot_history`** (`PASS` v`0.12.0`, `v2-core`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2`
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
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/events_v3_managed`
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
[^30]: **`iceberg-rust` / `v3.partition_to_liquid_clustering`** (`FAIL` v`0.11.0`, `v3-uc`) — HTTP n/a
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables (clustered_v3)`
    - `response`: `Unexpected: Received response with unexpected status code`
    - `stderr`: `Unexpected: Received response with unexpected status code`
[^31]: **`datafusion` / `v3.partition_to_liquid_clustering`** (`FAIL` v`54.2.0 (iceberg-datafusion 0.11.0)`, `v3-uc`) — HTTP n/a
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables (clustered_v3)`
    - `response`: `Unexpected: Received response with unexpected status code`
    - `stderr`: `Unexpected: Received response with unexpected status code`
[^32]: **`duckdb` / `v3.partition_to_liquid_clustering`** (`UNSUPPORTED` v`2.0.1`, `v3-uc`) — HTTP n/a
    - `request`: `duckdb v3.partition_to_liquid_clustering`
    - `response`: `duckdb 2.0.1 does not support Iceberg REST partitioned CREATE TABLE or liquid clustering (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `stderr`: `duckdb 2.0.1 does not support Iceberg REST partitioned CREATE TABLE or liquid clustering (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `notes`: Unsupported in duckdb 2.0.1
[^33]: **`pyiceberg` / `v3.partition_to_liquid_clustering`** (`FAIL` v`0.12.0`, `v3-uc`) — HTTP n/a
    - `request`: `pyiceberg v3.partition_to_liquid_clustering`
    - `response`: `ForbiddenException: Not authorized to make this request. (request_id: c0c86a86-447f-494d-8c28-0ac33f87c39a)`
    - `stderr`: `ForbiddenException: Not authorized to make this request. (request_id: c0c86a86-447f-494d-8c28-0ac33f87c39a)`
[^34]: **`iceberg-rust` / `views.list_and_load`** (`UNSUPPORTED` v`0.11.0`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: `iceberg-catalog-rest 0.11.0 lacks ViewCatalog support (raw REST endpoint returned HTTP 200; upstream: https://github.com/apache/iceberg-rust/issues/490)`
    - `stderr`: `iceberg-catalog-rest 0.11.0 lacks ViewCatalog support (raw REST endpoint returned HTTP 200; upstream: https://github.com/apache/iceberg-rust/issues/490)`
    - `notes`: Catalog advertises External UC Views, but driver lacks ViewCatalog API (apache/iceberg-rust#490)
[^35]: **`datafusion` / `views.list_and_load`** (`UNSUPPORTED` v`54.2.0 (iceberg-datafusion 0.11.0)`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: `iceberg-datafusion 0.11.0 does not register Iceberg REST views (raw REST endpoint returned HTTP 200; upstream: https://github.com/apache/iceberg-rust/issues/490)`
    - `stderr`: `iceberg-datafusion 0.11.0 does not register Iceberg REST views (raw REST endpoint returned HTTP 200; upstream: https://github.com/apache/iceberg-rust/issues/490)`
    - `notes`: Catalog advertises External UC Views, but driver lacks ViewCatalog API (apache/iceberg-rust#490)
[^36]: **`duckdb` / `views.list_and_load`** (`UNSUPPORTED` v`2.0.1`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/views`
    - `response`: `duckdb 2.0.1 duckdb-iceberg does not register Iceberg REST views (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `stderr`: `duckdb 2.0.1 duckdb-iceberg does not register Iceberg REST views (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs)`
    - `notes`: Catalog returned HTTP 200, but duckdb 2.0.1 lacks Iceberg REST View support
[^37]: **`pyiceberg` / `views.list_and_load`** (`UNSUPPORTED` v`0.12.0`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: `pyiceberg 0.12.0 lacks Iceberg REST View catalog API (upstream: https://github.com/apache/iceberg-python/issues/972)`
    - `stderr`: `pyiceberg 0.12.0 lacks Iceberg REST View catalog API (upstream: https://github.com/apache/iceberg-python/issues/972)`
    - `notes`: pyiceberg 0.12.0 REST catalog view probe (views.list_and_load)
[^38]: **`iceberg-rust` / `views.dialect_resolution`** (`UNSUPPORTED` v`0.11.0`, `views-credentials`) — HTTP n/a
    - `request`: `N/A (library capability check)`
    - `response`: `No SQL parser/planner in iceberg crate`
    - `stderr`: `iceberg-rust 0.11.0 is a catalog/table library without a SQL dialect planner (https://github.com/apache/iceberg-rust)`
    - `notes`: SQL dialect resolution requires a query engine (out of scope for iceberg-rust core)
[^39]: **`datafusion` / `views.dialect_resolution`** (`UNSUPPORTED` v`54.2.0 (iceberg-datafusion 0.11.0)`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: ``iceberg-datafusion 54.2.0 (iceberg-datafusion 0.11.0) parsed `spark` SQL AST, but catalog-qualified view planning failed (upstream: https://github.com/apache/iceberg-rust/issues/490): Error during planning: table 'ice...``
    - `stderr`: ``iceberg-datafusion 54.2.0 (iceberg-datafusion 0.11.0) parsed `spark` SQL AST, but catalog-qualified view planning failed (upstream: https://github.com/apache/iceberg-rust/issues/490): Error during planning: table 'ice...``
    - `notes`: Spark/UC view SQL requires catalog-qualified view resolution not yet in iceberg-datafusion (apache/iceberg-rust#490)
[^40]: **`duckdb` / `views.dialect_resolution`** (`UNSUPPORTED` v`2.0.1`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/views/active_orders_view`
    - `response`: `DuckDB 2.0.1 SQL resolution failed (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs): Catalog Error: Table with name "icegauge_s3.icegauge_tck.orders_v2" does not exist because schema "ice...`
    - `stderr`: `DuckDB 2.0.1 SQL resolution failed (https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs): Catalog Error: Table with name "icegauge_s3.icegauge_tck.orders_v2" does not exist because schema "ice...`
[^41]: **`iceberg-rust` / `cred.vended_credentials`** (`UNSUPPORTED` v`0.11.0`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2 [X-Iceberg-Access-Delegation: vended-credentials]`
    - `response`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `s3://` storage (Databricks UC Iceberg REST does not vend `s3` credentials here, whereas UC temporar...``
    - `stderr`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `s3://` storage (Databricks UC Iceberg REST does not vend `s3` credentials here, whereas UC temporar...``
    - `notes`: Catalog returned zero vended credentials for `s3://` storage
[^42]: **`datafusion` / `cred.vended_credentials`** (`UNSUPPORTED` v`54.2.0 (iceberg-datafusion 0.11.0)`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2 [X-Iceberg-Access-Delegation: vended-credentials]`
    - `response`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `s3://` storage (Databricks UC Iceberg REST does not vend `s3` credentials here, whereas UC temporar...``
    - `stderr`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `s3://` storage (Databricks UC Iceberg REST does not vend `s3` credentials here, whereas UC temporar...``
    - `notes`: Catalog returned zero vended credentials for `s3://` storage
[^43]: **`duckdb` / `cred.vended_credentials`** (`UNSUPPORTED` v`2.0.1`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2 [X-Iceberg-Access-Delegation: vended-credentials]`
    - `response`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `s3://` storage (Databricks UC Iceberg REST does not vend `s3` credentials here)``
    - `stderr`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `s3://` storage (Databricks UC Iceberg REST does not vend `s3` credentials here)``
    - `notes`: Catalog returned zero vended credentials for `s3://` storage
[^44]: **`pyiceberg` / `cred.vended_credentials`** (`UNSUPPORTED` v`0.12.0`, `views-credentials`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2 [X-Iceberg-Access-Delegation: vended-credentials]`
    - `response`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `s3://` storage (Databricks UC Iceberg REST does not vend `s3` credentials here)``
    - `stderr`: ``Provider gap: catalog returned HTTP 200 with empty storage-credentials, config credential keys, and /credentials for `s3://` storage (Databricks UC Iceberg REST does not vend `s3` credentials here)``
    - `notes`: Catalog returned zero vended credentials for `s3://` storage
[^45]: **`iceberg-rust` / `conc.optimistic_conflict`** (`PASS` v`0.11.0`, `concurrency-abac`) — HTTP 409
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `catalog enforced optimistic concurrency and surfaced 409 CommitFailedException`
    - `ErrorModel`: `{"error":{"code":409,"message":"Requirement failed: branch main has changed: expected id 999999 != 3148191468037572432 (request_id: 03c9d63e-3afa-44e4-8703-a252402e624f)","type":"CommitFailedException"}}`
    - `notes`: catalog enforced optimistic concurrency and surfaced 409 CommitFailedException
[^46]: **`datafusion` / `conc.optimistic_conflict`** (`PASS` v`54.2.0 (iceberg-datafusion 0.11.0)`, `concurrency-abac`) — HTTP 409
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `catalog enforced optimistic concurrency and surfaced 409 CommitFailedException`
    - `ErrorModel`: `{"error":{"code":409,"message":"Requirement failed: branch main has changed: expected id 999999 != 3148191468037572432 (request_id: 0d463d3e-325b-4564-a002-652a3a26937d)","type":"CommitFailedException"}}`
    - `notes`: catalog enforced optimistic concurrency and surfaced 409 CommitFailedException
[^47]: **`duckdb` / `conc.optimistic_conflict`** (`PASS` v`2.0.1`, `concurrency-abac`) — HTTP 409
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `catalog enforced optimistic concurrency (409 CommitFailedException)`
    - `ErrorModel`: `{"error":{"code":409,"message":"Requirement failed: branch main has changed: expected id 999999 != 3148191468037572432 (request_id: f6778cb0-e1a4-4835-badb-48899866ae5a)","type":"CommitFailedException"}}`
    - `notes`: catalog enforced optimistic concurrency (409 CommitFailedException)
[^48]: **`pyiceberg` / `conc.optimistic_conflict`** (`PASS` v`0.12.0`, `concurrency-abac`) — HTTP 409
    - `request`: `POST /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/orders_v2`
    - `response`: `catalog enforced optimistic concurrency (409 CommitFailedException)`
    - `ErrorModel`: `{"error":{"code":409,"message":"Requirement failed: branch main has changed: expected id 999999 != 3148191468037572432 (request_id: 41ccd24c-16c9-46ac-8a79-d853463670c7)","type":"CommitFailedException"}}`
    - `notes`: catalog enforced optimistic concurrency (409 CommitFailedException)
[^49]: **`iceberg-rust` / `abac.row_filter_column_mask`** (`PASS` v`0.11.0`, `concurrency-abac`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/abac_customers`
    - `response`: `ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)`
    - `notes`: ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)
[^50]: **`datafusion` / `abac.row_filter_column_mask`** (`PASS` v`54.2.0 (iceberg-datafusion 0.11.0)`, `concurrency-abac`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/abac_customers`
    - `response`: `ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)`
    - `notes`: ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)
[^51]: **`duckdb` / `abac.row_filter_column_mask`** (`PASS` v`2.0.1`, `concurrency-abac`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/abac_customers`
    - `response`: `ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)`
    - `notes`: ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)
[^52]: **`pyiceberg` / `abac.row_filter_column_mask`** (`PASS` v`0.12.0`, `concurrency-abac`) — HTTP 200
    - `request`: `GET /v1/catalogs/icegauge_s3/namespaces/icegauge_tck/tables/abac_customers`
    - `response`: `ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)`
    - `notes`: ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)

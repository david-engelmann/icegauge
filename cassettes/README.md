# Scrubbed Iceberg REST Cassettes

Replay locally with zero cloud spend:

```bash
icegauge replay --cassettes cassettes/synthetic-uc/ --listen 127.0.0.1:8181
```

Verify that every cassette is valid JSON and free of leaked credentials or Databricks workspace hostnames:

```bash
icegauge verify-cassettes --cassettes cassettes/synthetic-uc/
```

## `synthetic-uc/` Coverage

| Cassette | Method & Path | Purpose |
| --- | --- | --- |
| `01_get_config.json` | `GET /v1/config` | Catalog config overrides (`prefix=main`) and advertised endpoints |
| `02_post_oauth_tokens.json` | `POST /v1/oauth/tokens` | Scrubbed OAuth2 token response |
| `03_get_namespaces.json` | `GET /v1/main/namespaces` | Namespace listing (`icegauge_tck`) |
| `04_get_namespace_icegauge_tck.json` | `GET /v1/main/namespaces/icegauge_tck` | Namespace properties |
| `05_get_tables.json` | `GET /v1/main/namespaces/icegauge_tck/tables` | Table discovery (`orders_v2`, `events_v3_managed`, `clustered_v3`) |
| `06_post_create_table_v2.json` | `POST .../tables` (`orders_v2`) | Iceberg v2 table creation |
| `07_get_table_v2.json` | `GET .../tables/orders_v2` | Iceberg v2 metadata with 2 snapshots |
| `08_post_commit_v2_schema_evolution.json` | `POST .../tables/orders_v2` (`add-schema`) | v2 schema evolution commit |
| `09_get_table_v3_managed.json` | `GET .../tables/events_v3_managed` | UC Managed Iceberg v3 (DVs, row lineage, `VARIANT`) |
| `10_post_create_clustered_v3.json` | `POST .../tables` (`clustered_v3`) | Partition spec translated to liquid clustering |
| `11_get_table_clustered_v3.json` | `GET .../tables/clustered_v3` | Liquid clustering reload verification |
| `12_get_table_v2_vended_creds.json` | `GET .../tables/orders_v2` (`vended-credentials`) | Scrubbed `storage-credentials` delegation |
| `13_get_views.json` | `GET .../views` | External UC Views listing |
| `14_get_view_active_orders.json` | `GET .../views/active_orders_view` | External UC View metadata (`spark` dialect) |
| `15_post_commit_conflict_409.json` | `POST .../tables/orders_v2` (`999999`) | HTTP `409` `CommitFailedException` `ErrorModel` |
| `16_get_abac_customers_403.json` | `GET .../tables/abac_customers` | HTTP `403` `ForbiddenException` ABAC `ErrorModel` |

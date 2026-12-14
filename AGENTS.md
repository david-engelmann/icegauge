# AGENTS.md — icegauge

`icegauge` is an executable multi-engine conformance suite, compatibility matrix generator, and offline VCR replay server for Iceberg REST Catalogs (`iceberg-rust`, DataFusion, DuckDB, PyIceberg), targeting Databricks Unity Catalog Managed Iceberg v3 and External UC Views.

## Workspace Layout
- `crates/icegauge-spec`: Conformance check definitions, catalog profiles, and structured report/matrix types.
- `crates/icegauge-vcr`: Transparent HTTP recording proxy (`record`) and offline Iceberg REST replay server (`replay`) with automatic credential/token/hostname scrubbing.
- `crates/icegauge-engines`: Engine drivers (native Rust `iceberg-rust` + DataFusion, plus subprocess adapters for DuckDB and PyIceberg in `python/icegauge_pyiceberg/`).
- `crates/icegauge-cli`: `icegauge` CLI (`run`, `record`, `replay`, `report`, `capture`).

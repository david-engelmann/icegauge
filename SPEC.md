# Technical Specification — icegauge

## CLI Contract (`icegauge`)
- `icegauge run --profile profiles/local-polaris.toml --engines iceberg-rust,datafusion,duckdb,pyiceberg --out results.json`
- `icegauge record --upstream https://<workspace>/api/2.1/unity-catalog/iceberg-rest --listen 127.0.0.1:8181 --out cassettes/unity-catalog/`
- `icegauge replay --cassettes cassettes/synthetic-uc/ --listen 127.0.0.1:8181`
- `icegauge report --input results.json --format markdown`
- `icegauge capture --profile profiles/unity-catalog.toml --out cassettes/unity-catalog/`

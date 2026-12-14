---
trigger: always_on
---
# Architecture Rules for icegauge

- Never collapse engine failures into opaque booleans. Record exact HTTP status codes, Iceberg REST `ErrorModel` JSON payloads, engine versions, p50/p95 latencies, and concise stderr excerpts.
- Keep `icegauge-vcr` deterministic and self-contained so engine maintainers (`iceberg-rust`, DataFusion, DuckDB, PyIceberg) can replay Unity Catalog REST responses locally with zero Databricks spend.
- Treat Unity Catalog Managed Iceberg v3 as the flagship target while staying generic across any Iceberg REST Catalog (Lakekeeper, Apache Polaris, UC).

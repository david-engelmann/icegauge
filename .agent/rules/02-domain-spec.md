---
trigger: model_decision
description: Apply when implementing Iceberg REST conformance checks or Unity Catalog Managed Iceberg v3 probes
---
# Unity Catalog Managed Iceberg v3 & REST Spec Quirks

- **Iceberg v3 defaults on Databricks Unity Catalog (Beta Nov 30, 2026):**
  - Supports deletion vectors, row tracking / row lineage, `VARIANT` columns, and automatic liquid clustering (`CLUSTER BY`).
  - External engines creating Managed Iceberg tables with partition columns have them translated into liquid clustering keys (`CLUSTER BY`). Verify creation + metadata reload behavior per engine.
- **External UC Views via Iceberg REST (Beta Nov 13, 2026):**
  - Probe `/v1/{prefix}/namespaces/{ns}/views` list/load/resolve semantics and SQL dialect mismatch behavior.
- **Credential Vending & Concurrency:**
  - Verify `X-Iceberg-Access-Delegation: vended-credentials`, optimistic concurrent commit conflict retries, and ABAC row-filter / column-mask read behavior.

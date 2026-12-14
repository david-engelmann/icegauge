# icegauge Conformance Diff

- **Baseline:** `unity-catalog` (`warehouse=icegauge_r2`, `2026-12-13T20:00:26.015826+00:00`)
- **Candidate:** `unity-catalog-s3` (`warehouse=icegauge_s3`, `2026-12-13T20:24:03.832398+00:00`)

## Summary

| Total | Regressions | Fixed | Changed | Added | Removed | Unchanged |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 68 | 6 | 0 | 0 | 0 | 0 | 62 |

## Verdict Changes

| Diff | Engine | Check | Baseline | Candidate | p50 Delta (ms) | Notes |
| --- | --- | --- | --- | --- | ---: | --- |
| REGRESSION | `datafusion` | `v2.create_table` | PASS | FAIL | -4319.27 | `Unexpected: Received response with unexpected status code` |
| REGRESSION | `iceberg-rust` | `v2.create_table` | PASS | FAIL | -4594.68 | `Unexpected: Received response with unexpected status code` |
| REGRESSION | `pyiceberg` | `v2.create_table` | PASS | FAIL | -5332.86 | `ForbiddenException: Not authorized to make this request. (request_id: 63b69481-0b91-4d2a-a68c-a00114ebf478)` |
| REGRESSION | `datafusion` | `v2.schema_evolution` | PASS | FAIL | -11227.64 | `Unexpected: Received response with unexpected status code` |
| REGRESSION | `iceberg-rust` | `v2.schema_evolution` | PASS | FAIL | -11599.00 | `Unexpected: Received response with unexpected status code` |
| REGRESSION | `pyiceberg` | `v2.schema_evolution` | PASS | FAIL | -11360.71 | `ForbiddenException: Not authorized to make this request. (request_id: d43e98f0-8892-491a-ac7c-032cf4b412a4)` |

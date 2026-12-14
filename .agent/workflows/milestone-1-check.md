---
description: Audit Milestone 1 readiness before wrapping up icegauge
---
Verify every Milestone 1 gate before producing the final Walkthrough artifact:

- [ ] Conformance registry covers Discovery, v2 Core, v3 / UC Managed Iceberg (deletion vectors, row lineage, VARIANT, liquid clustering), External Views, credential vending, and concurrent commits
- [ ] Native Rust drivers for iceberg-rust and DataFusion plus subprocess runners for DuckDB and PyIceberg execute cleanly
- [ ] VCR proxy (`icegauge record`) and replay server (`icegauge replay`) scrub all auth headers, vended credentials, and workspace hostnames
- [ ] `icegauge report --format markdown` produces a pass/fail/unsupported + p50/p95 latency matrix with exact HTTP/ErrorModel footnotes
- [ ] All `cargo test --workspace` tests pass completely offline using recorded cassettes

Run `/verify` and confirm zero warnings, zero skipped core tests, and zero network calls required for `cargo test --workspace`.

Read `AGENTS.md`, `SPEC.md`, `profiles/unity-catalog.toml`, and all files under `.agent/rules/` before modifying code.

Execute **Milestone 1** for `icegauge` completely offline ($0 cloud spend): an executable multi-engine conformance suite, compatibility matrix generator, and token-scrubbing VCR replay server for Iceberg REST Catalogs targeting Databricks Unity Catalog Managed Iceberg v3 and External UC Views.

### Execution Steps
1. **Plan & wire dependencies:** Produce an Implementation Plan artifact, add compatible `iceberg`, `iceberg-catalog-rest`, `datafusion`, and `iceberg-datafusion` (or clean version-matched equivalents) to `crates/icegauge-engines/Cargo.toml`, and verify `cargo check --workspace` passes cleanly.
2. **Implement `icegauge-spec`:**
   - Define the structured conformance registry across 5 suites: (1) Discovery & OAuth/REST Config, (2) Iceberg v2 Core (CRUD, snapshots, schema evolution), (3) Iceberg v3 & UC Managed Iceberg (format v3 metadata, deletion vectors, row lineage, VARIANT, partition-to-liquid-clustering translation), (4) External UC Views & Credential Vending (`X-Iceberg-Access-Delegation: vended-credentials`), and (5) Optimistic Concurrency & ABAC filter probes.
   - Capture exact HTTP status codes, Iceberg REST `ErrorModel` JSON payloads, engine versions, p50/p95 latencies, and stderr excerpts on every check.
3. **Implement `icegauge-vcr`:**
   - Transparent HTTP/HTTPS recording proxy (`icegauge record`) and deterministic offline Iceberg REST replay server (`icegauge replay`).
   - Strict automatic scrubbing of `Authorization` headers, OAuth tokens, vended S3/Azure/GCS credentials, and `*.cloud.databricks.com` / `*.azuredatabricks.net` hostnames.
   - Seed a realistic cassette bundle under `cassettes/synthetic-uc/` exercising v2, v3, Views, vended credentials, and an intentional error payload so offline replay works out of the box.
4. **Implement `icegauge-engines` & `icegauge-cli`:**
   - Implement native Rust engine drivers (`iceberg-rust`, `datafusion`) and subprocess drivers (`duckdb`, `pyiceberg` via `python/icegauge_pyiceberg/runner.py`) with clean capability detection if optional external binaries are absent in CI.
   - Wire `icegauge run`, `icegauge record`, `icegauge replay`, `icegauge capture`, and `icegauge report --format markdown|json` producing a publication-ready Markdown compatibility matrix with error footnotes.
5. **Test & Verify:**
   - Write offline end-to-end tests spinning up `icegauge replay` on `cassettes/synthetic-uc/`, running engine checks, proving scrubber guarantees against leaked secrets, and asserting Markdown matrix output.
   - Update `README.md` with a sample generated compatibility matrix and CLI usage.
   - Run `/verify` and `/milestone-1-check`, then output a Walkthrough artifact with real test output and sample matrix.

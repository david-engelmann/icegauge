---
trigger: model_decision
description: Apply when writing VCR cassette scrubbing, replay logic, or conformance tests
---
# VCR Scrubbing & Conformance Testing Rules

- Every cassette written by `icegauge-vcr` MUST scrub:
  - `Authorization` headers and OAuth `access_token` / `client_secret` JSON fields
  - Vended cloud credentials (`s3.access-key-id`, `s3.secret-access-key`, `s3.session-token`, Azure SAS tokens, GCS OAuth tokens)
  - Workspace hostnames (`*.cloud.databricks.com`, `*.azuredatabricks.net`) -> replaced with `https://catalog.example.test`
- All workspace unit and replay integration tests must pass with zero network calls.

# Security Policy

## Reporting a Vulnerability or Secret Leak

If you discover a security vulnerability, credential-scrubbing bypass, or unredacted secret in any committed fixture, cassette, or report, please **do not open a public issue with secret contents**. Instead, report it privately to the maintainers via GitHub Security Advisories (`Security -> Advisories -> Report a vulnerability`) or by direct maintainer contact, including:

- A minimal synthetic reproduction input (never real credentials or tokens)
- The `icegauge` version and output format affected (JSON cassette, JSON report, Markdown, HTML, or stdout/stderr)

We will acknowledge reports within 48 hours and treat any scrubbing bypass as a release-blocking fix paired with a regression test.

---

## Automated Secret Scrubbing & Leak Verification

Every artifact emitted by `icegauge` passes through a shared, single-source-of-truth sanitizer (`icegauge_spec::scrub`) before persistence:

### What `icegauge` Redacts Automatically

- **Authentication headers:** `Authorization`, `Proxy-Authorization`, `Cookie`, `Set-Cookie`, `X-Databricks-Org-Id`, and any header whose name contains `token`, `secret`, `key`, `credential`, `signature`, or `sas` (while preserving safe Iceberg protocol headers such as `X-Iceberg-Access-Delegation`, `Content-Type`, `Accept`, `X-Request-Id`, `X-Client-Version`, and `User-Agent`).
- **OAuth & authorization tokens:** `Authorization: Bearer <token>` headers/strings, `access_token`, `refresh_token`, `id_token`, `client_secret`, `bearer_token`, JWTs (`eyJ...`), GCS OAuth tokens (`ya29....`), Databricks PATs (`dapi...`), and Databricks Service Principal OAuth secrets (`dose...`).
- **Vended cloud storage credentials (both JSON keys and inline strings):** `s3.access-key-id`, `s3.secret-access-key`, `s3.session-token`, `r2.access-key-id`, `r2.secret-access-key`, `r2.session-token`, AWS access keys (`AKIA...`, `ASIA...`, `AIDA...`, `AROA...`), AWS STS session tokens (`IQoJb3JpZ2luX2Vj...`, `FwoGZXIvYXdz...`), `aws_access_key_id`, `aws_secret_access_key`, `aws_session_token`, Azure SAS (`adls.sas-token`, `*.sas-token`), and `gcs.oauth2.token`.
- **Signed URL query parameters:** `X-Amz-Signature`, `X-Amz-Credential`, `X-Amz-Security-Token`, `X-Goog-Signature`, `X-Goog-Credential`, `AWSAccessKeyId`, `Signature`, and `sig`.
- **Workspace hostnames & emails:** `*.cloud.databricks.com`, `*.azuredatabricks.net`, and `*.gcp.databricks.com` are replaced with `catalog.example.test`; email addresses are replaced with `[REDACTED-EMAIL]` (while preserving object-storage authorities such as `r2://bucket@account.r2.cloudflarestorage.com`).
- **Query parameters:** `token`, `access_token`, `refresh_token`, `id_token`, `sig`, `signature`, `sas`, `sas_token`, `secret`, `client_secret`, `key`, `credential`, `password`, and AWS/GCS pre-signed query keys.

### Pre-Write Gate & Auditing CLI

- `icegauge run`, `icegauge report`, and `icegauge capture` run `scrub_report` and verify `assert_no_secrets` **before** writing any JSON, Markdown, or HTML file to disk.
- `icegauge verify-cassettes --cassettes <dir>` validates cassette JSON schemas and fails non-zero on any secret pattern match.
- `icegauge verify-outputs --path <dir-or-file>` recursively audits committed and generated artifacts (`.json`, `.md`, `.html`, `.txt`, `.toml`, `.log`, `.xml`, `.svg`) for leaked secrets and runs in CI on `cassettes/`, `reports/`, `docs/`, and `profiles/`.

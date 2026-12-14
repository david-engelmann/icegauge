# Contributing to `icegauge`

Thank you for contributing to `icegauge`!

## Development Principles

1. **Zero opaque booleans:** Every conformance check must record exact HTTP status codes, Iceberg REST `ErrorModel` JSON payloads, engine versions, p50/p95 latencies, and concise `stderr` excerpts.
2. **Offline determinism:** All workspace unit and integration tests (`cargo test --workspace --offline`) must pass with `$0` cloud spend and zero external network calls using `icegauge-vcr` cassettes.
3. **Zero leaked secrets:** Any cassette added or modified under `cassettes/` must pass `icegauge verify-cassettes` (`Authorization` headers, OAuth tokens, vended S3/Azure/GCS credentials, `x-databricks-org-id`, and Databricks workspace hostnames scrubbed).

## Local Verification Checklist

Run these checks before opening a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
cargo run -p icegauge-cli -- verify-cassettes --cassettes cassettes/synthetic-uc
cargo run -p icegauge-cli -- verify-outputs --path cassettes --path reports
python3 -m py_compile python/icegauge_pyiceberg/runner.py
python3 -m unittest discover -s python/tests -v
```

## Adding a Conformance Check or Engine Driver

- **New check:** Register the `CheckSpec` under the appropriate `CheckSuite` in `crates/icegauge-spec/src/checks.rs`, implement execution in `crates/icegauge-engines/src/` (`iceberg_rust.rs`, `datafusion.rs`) and `python/icegauge_pyiceberg/runner.py`, and add/verify a cassette in `cassettes/synthetic-uc/` if the check exercises a REST endpoint.
- **New cassette:** Use `icegauge record` or `icegauge capture`, then audit with `icegauge verify-cassettes --cassettes <dir>` before committing.

## Release & OIDC Trusted Publishing

Tagging a release (`v*`) triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds Linux/macOS release archives, creates a draft GitHub Release, publishes `icegauge-pyiceberg` to PyPI via `pypa/gh-action-pypi-publish` (`pypi` GitHub environment, OIDC `id-token: write`), and publishes the workspace crates to `crates.io` via `rust-lang/crates-io-auth-action` (`crates-io` GitHub environment, OIDC `id-token: write`).

### One-Time `crates.io` Bootstrap (Before First `0.1.0` CI Publish)

PyPI supports Pending Trusted Publishers before first upload (`icegauge-pyiceberg` is pre-registered for `david-engelmann/icegauge` -> `release.yml` / `pypi`), whereas `crates.io` requires each crate to exist on the registry before Trusted Publishing can be enabled in its `Settings -> Trusted Publishing`. For the initial `0.1.0` publish only:

```bash
cargo login
cargo publish -p icegauge-spec --locked && sleep 25
cargo publish -p icegauge-vcr --locked && sleep 25
cargo publish -p icegauge-engines --locked && sleep 25
cargo publish -p icegauge-cli --locked
```

Then configure GitHub Trusted Publishing on each of the four crates on `crates.io` (`owner: david-engelmann`, `repo: icegauge`, `workflow: release.yml`, `environment: crates-io`) and revoke the local API token so all subsequent `v*` tags publish end-to-end via OIDC with zero stored secrets.

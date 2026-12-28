<p align="center">
  <a href="https://david-engelmann.github.io/icegauge/">
    <img src="https://david-engelmann.github.io/icegauge/social-preview.png" alt="icegauge — Multi-Engine Apache Iceberg REST Conformance Suite &amp; VCR Replay Proxy" width="100%">
  </a>
</p>

<h3 align="center">PyIceberg (<code>0.12.x</code>) and DuckDB (<code>2.0.x</code>) subprocess conformance driver for <a href="https://github.com/david-engelmann/icegauge">icegauge</a></h3>

<p align="center">
  <a href="https://pypi.org/project/icegauge-pyiceberg/"><img src="https://img.shields.io/pypi/v/icegauge-pyiceberg.svg?label=pypi" alt="PyPI"></a>
  <a href="https://crates.io/crates/icegauge-cli"><img src="https://img.shields.io/crates/v/icegauge-cli.svg?label=crates.io" alt="Crates.io"></a>
  <a href="https://david-engelmann.github.io/icegauge/"><img src="https://img.shields.io/badge/Live%20Portal-GitHub%20Pages-0ea5e9" alt="Live Matrix Portal"></a>
  <a href="https://github.com/david-engelmann/icegauge/blob/main/LICENSE"><img src="https://img.shields.io/badge/License-MIT-3b82f6.svg" alt="License: MIT"></a>
</p>

<p align="center">
  <strong><a href="https://david-engelmann.github.io/icegauge/">Live Matrix Portal</a></strong> &middot;
  <a href="https://david-engelmann.github.io/icegauge/reports/databricks-uc-matrix.html">R2 Matrix</a> &middot;
  <a href="https://david-engelmann.github.io/icegauge/reports/databricks-uc-s3-matrix.html">S3 Matrix</a> &middot;
  <a href="https://david-engelmann.github.io/icegauge/reports/databricks-r2-vs-s3-diff.html">R2 vs S3 Diff</a> &middot;
  <a href="https://github.com/david-engelmann/icegauge">GitHub Repository</a>
</p>

---

## Installation

```bash
pip install icegauge-pyiceberg

# Install DuckDB Iceberg + HTTPFS extensions once:
python3 -c "import duckdb; c = duckdb.connect(); c.execute('INSTALL iceberg; INSTALL httpfs;')"
```

## Standalone Probe

This package ships the `icegauge-pyiceberg` console entrypoint and `icegauge_pyiceberg.runner` module, including pre-write credential scrubbing so engine error messages never leak tokens, AWS/R2 keys, JWTs, or signed URLs.

```bash
python3 -m icegauge_pyiceberg.runner --probe --engine pyiceberg
python3 -m icegauge_pyiceberg.runner --probe --engine duckdb
```

## Using With the `icegauge` CLI

Install the main Rust CLI via [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall) or [crates.io](https://crates.io/crates/icegauge-cli), then invoke all four engines (`iceberg-rust`, `datafusion`, `duckdb`, and `pyiceberg`) against a live catalog or scrubbed offline VCR cassettes:

```bash
cargo binstall icegauge-cli
icegauge doctor
icegauge run --profile profiles/unity-catalog.toml \
  --engines iceberg-rust,datafusion,duckdb,pyiceberg \
  --out results.json
```

See the [compatibility report](https://github.com/david-engelmann/icegauge/blob/main/COMPATIBILITY.md) and [security &amp; scrubbing policy](https://github.com/david-engelmann/icegauge/blob/main/SECURITY.md) for measured results across Databricks Unity Catalog (Cloudflare R2 &amp; Workspace S3).

---

MIT License &middot; Not affiliated with or endorsed by Databricks.

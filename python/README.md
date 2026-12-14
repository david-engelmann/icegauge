# icegauge-pyiceberg

PyIceberg (`0.12.x`) and DuckDB (`2.0.x`) subprocess conformance driver for [`icegauge`](https://github.com/david-engelmann/icegauge), an executable multi-engine Iceberg REST conformance suite and offline VCR replay tool.

## Installation

```bash
pip install icegauge-pyiceberg
# Install DuckDB Iceberg + HTTPFS extensions once
python3 -c "import duckdb; c = duckdb.connect(); c.execute('INSTALL iceberg; INSTALL httpfs;')"
```

## Usage

This package provides the `icegauge-pyiceberg` entrypoint and `icegauge_pyiceberg.runner` module invoked automatically by the `icegauge` CLI (`--engines pyiceberg,duckdb`).

```bash
python3 -m icegauge_pyiceberg.runner --probe --engine pyiceberg
python3 -m icegauge_pyiceberg.runner --probe --engine duckdb
```

---

Not affiliated with or endorsed by Databricks.

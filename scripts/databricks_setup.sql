-- =============================================================================
-- icegauge Live Databricks Unity Catalog Setup Script (Cost-Minimized)
-- =============================================================================
-- Run this script ONCE in Databricks SQL Editor on a **2X-Small Serverless SQL
-- Warehouse** (Auto Stop = 1-5 minutes), then **STOP the warehouse immediately**
-- after completion. `icegauge` talks directly to the Unity Catalog Iceberg REST
-- control plane (`/api/2.1/unity-catalog/iceberg-rest`), which consumes zero
-- SQL Warehouse compute once these fixture objects exist.
--
-- Prerequisites:
--   1. External Data Access is enabled on your Unity Catalog metastore.
--   2. Target catalog `icegauge_r2` exists (R2-backed; replace `icegauge_r2` below if using another UC
--      catalog, and match `warehouse = "<catalog>"` in profiles/unity-catalog.toml).
-- =============================================================================

CREATE SCHEMA IF NOT EXISTS icegauge_r2.icegauge_tck
COMMENT 'icegauge Iceberg REST conformance test fixtures (safe to DROP CASCADE)';

-- -----------------------------------------------------------------------------
-- 1. Format v2 baseline table (`orders_v2`) with 2 snapshots
-- -----------------------------------------------------------------------------
DROP TABLE IF EXISTS icegauge_r2.icegauge_tck.orders_v2;

CREATE TABLE icegauge_r2.icegauge_tck.orders_v2 (
  order_id    BIGINT    NOT NULL,
  status      STRING,
  total_cents BIGINT,
  updated_at  TIMESTAMP
)
USING ICEBERG
TBLPROPERTIES (
  'format-version' = '2'
);

-- Snapshot 1
INSERT INTO icegauge_r2.icegauge_tck.orders_v2 VALUES
  (1001, 'PAID', 4250, TIMESTAMP '2026-12-01 10:00:00'),
  (1002, 'PENDING', 1995, TIMESTAMP '2026-12-01 10:05:00');

-- Snapshot 2 (provides multi-snapshot history for v2.snapshot_history)
INSERT INTO icegauge_r2.icegauge_tck.orders_v2 VALUES
  (1003, 'PAID', 8900, TIMESTAMP '2026-12-01 10:15:00');

-- -----------------------------------------------------------------------------
-- 2. Unity Catalog Managed Iceberg v3 table (`events_v3_managed`)
--    - Format v3 + Deletion Vectors + Row Lineage + Liquid Clustering + VARIANT
--    - Note: VARIANT columns cannot appear in CLUSTER BY.
-- -----------------------------------------------------------------------------
DROP TABLE IF EXISTS icegauge_r2.icegauge_tck.events_v3_managed;

CREATE TABLE icegauge_r2.icegauge_tck.events_v3_managed (
  event_id BIGINT    NOT NULL,
  event_ts TIMESTAMP NOT NULL,
  payload  VARIANT
)
USING ICEBERG
CLUSTER BY (event_ts)
TBLPROPERTIES (
  'format-version' = '3',
  'iceberg.deletion-vectors.enabled' = 'true'
);

INSERT INTO icegauge_r2.icegauge_tck.events_v3_managed VALUES
  (1, TIMESTAMP '2026-12-01 12:00:00', parse_json('{"kind":"checkout","amount":4250}')),
  (2, TIMESTAMP '2026-12-01 12:01:00', parse_json('{"kind":"refund","amount":500}')),
  (3, TIMESTAMP '2026-12-01 12:02:00', parse_json('{"kind":"checkout","amount":8900}'));

-- Trigger a v3 deletion vector & row-lineage update
DELETE FROM icegauge_r2.icegauge_tck.events_v3_managed WHERE event_id = 2;

-- -----------------------------------------------------------------------------
-- 3. External Unity Catalog View (`active_orders_view`)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE VIEW icegauge_r2.icegauge_tck.active_orders_view AS
SELECT order_id, status, total_cents
FROM icegauge_r2.icegauge_tck.orders_v2
WHERE status = 'PAID';

-- -----------------------------------------------------------------------------
-- 4. ABAC-governed table (`abac_customers`) with Row Filter & Column Mask
--    Tests honest HTTP 403 / denial propagation on external REST clients without
--    server-side ABAC planning.
-- -----------------------------------------------------------------------------
DROP TABLE IF EXISTS icegauge_r2.icegauge_tck.abac_customers;

CREATE OR REPLACE FUNCTION icegauge_r2.icegauge_tck.region_filter(region STRING)
RETURNS BOOLEAN
RETURN region = 'us-west';

CREATE OR REPLACE FUNCTION icegauge_r2.icegauge_tck.mask_email(email STRING)
RETURNS STRING
RETURN CONCAT('***@', SPLIT(email, '@')[1]);

CREATE TABLE icegauge_r2.icegauge_tck.abac_customers (
  customer_id BIGINT NOT NULL,
  region      STRING,
  email       STRING
)
USING ICEBERG
TBLPROPERTIES (
  'format-version' = '2'
);

INSERT INTO icegauge_r2.icegauge_tck.abac_customers VALUES
  (1, 'us-west', 'alice@example.com'),
  (2, 'eu-central', 'bob@example.com');

ALTER TABLE icegauge_r2.icegauge_tck.abac_customers
  SET ROW FILTER icegauge_r2.icegauge_tck.region_filter ON (region);

ALTER TABLE icegauge_r2.icegauge_tck.abac_customers
  ALTER COLUMN email SET MASK icegauge_r2.icegauge_tck.mask_email;

-- Verify fixtures exist before stopping the SQL Warehouse:
SHOW TABLES IN icegauge_r2.icegauge_tck;

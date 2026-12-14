-- =============================================================================
-- icegauge Live Databricks Unity Catalog Teardown Script
-- =============================================================================
-- Run this in Databricks SQL Editor after `icegauge capture` and cassette
-- verification succeed to remove all fixture tables, views, and UDFs.
--
-- Manual post-capture checklist to ensure zero ongoing spend:
--   1. Run the DROP SCHEMA statement below.
--   2. Confirm your Serverless SQL Warehouse is Stopped (or Delete it).
--   3. Revoke/delete the temporary PAT or Service Principal secret used during capture.
--   4. Unset local env vars: `unset DATABRICKS_TOKEN DATABRICKS_CLIENT_SECRET`.
-- =============================================================================

DROP SCHEMA IF EXISTS icegauge_r2.icegauge_tck CASCADE;

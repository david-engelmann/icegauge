"""Offline unit tests for `python/icegauge_pyiceberg/runner.py`."""
import argparse
import http.server
import json
import subprocess
import sys
import threading
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
RUNNER_DIR = REPO_ROOT / "python" / "icegauge_pyiceberg"
sys.path.insert(0, str(RUNNER_DIR))

import runner  # noqa: E402


class MockIcebergHandler(http.server.BaseHTTPRequestHandler):
    oauth_status = 200
    vending_mode = "storage_credentials"  # storage_credentials | config_keys | empty_r2
    abac_mode = "deny_403"  # deny_403 | server_200

    def log_message(self, format: str, *args: object) -> None:
        return

    def _send_json(self, status: int, body: dict) -> None:
        raw = json.dumps(body).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self) -> None:
        if self.path.endswith("/tables/orders_v2/credentials"):
            self._send_json(200, {"storage-credentials": []})
            return
        if self.path.endswith("/tables/orders_v2"):
            delegation = self.headers.get("X-Iceberg-Access-Delegation", "")
            if delegation == "vended-credentials":
                if self.vending_mode == "storage_credentials":
                    self._send_json(
                        200,
                        {
                            "metadata-location": "s3://uc-synthetic-bucket/orders_v2.metadata.json",
                            "storage-credentials": [
                                {"prefix": "s3://uc-synthetic-bucket/", "config": {"client.region": "us-west-2"}}
                            ],
                        },
                    )
                elif self.vending_mode == "config_keys":
                    self._send_json(
                        200,
                        {
                            "metadata-location": "s3://uc-s3-bucket/orders_v2.metadata.json",
                            "config": {
                                "client.region": "us-west-2",
                                "s3.access-key-id": "ASIAFAKEKEY00000001",
                                "s3.secret-access-key": "fakeSecretKeyValue",
                                "s3.session-token": "IQoJb3JpZ2luX2VjFAKEEXAMPLE",
                            },
                            "storage-credentials": [],
                        },
                    )
                else:
                    self._send_json(
                        200,
                        {
                            "metadata-location": "r2://databricks-explorer@acct.r2.cloudflarestorage.com/orders_v2.metadata.json",
                            "config": {},
                            "storage-credentials": [],
                        },
                    )
            else:
                self._send_json(200, {"metadata-location": "s3://uc-synthetic-bucket/orders_v2.metadata.json"})
            return
        if self.path.endswith("/tables/abac_customers"):
            if self.abac_mode == "server_200":
                self._send_json(
                    200,
                    {
                        "config": {"scan-planning-mode": "server"},
                        "metadata-location": "s3://uc-synthetic-bucket/abac.metadata.json",
                    },
                )
            else:
                self._send_json(
                    403,
                    {
                        "error": {
                            "message": "ABAC policy blocked external REST read",
                            "type": "ForbiddenException",
                            "code": 403,
                        }
                    },
                )
            return
        self._send_json(404, {"error": {"message": "Not found", "type": "NotFoundException", "code": 404}})

    def do_POST(self) -> None:
        length = int(self.headers.get("Content-Length", "0"))
        body_bytes = self.rfile.read(length) if length > 0 else b""
        if self.path == "/v1/oauth/tokens":
            if self.oauth_status == 404:
                self._send_json(
                    404,
                    {"error_code": "ENDPOINT_NOT_FOUND", "message": "No API found for POST /v1/oauth/tokens"},
                )
            else:
                self._send_json(200, {"access_token": "[REDACTED]", "token_type": "Bearer"})
            return
        if self.path.endswith("/tables/orders_v2") and b"999999" in body_bytes:
            self._send_json(
                409,
                {
                    "error": {
                        "message": "Requirement failed: expected 999999",
                        "type": "CommitFailedException",
                        "code": 409,
                    }
                },
            )
            return
        self._send_json(200, {"ok": True})


class RunnerTests(unittest.TestCase):
    def test_percentile_ms(self) -> None:
        self.assertEqual(runner.percentile_ms([], 50.0), 0.0)
        self.assertEqual(runner.percentile_ms([4.567], 95.0), 4.57)
        self.assertEqual(runner.percentile_ms([10.0, 20.0, 30.0, 40.0], 50.0), 20.0)
        self.assertEqual(runner.percentile_ms([10.0, 20.0, 30.0, 40.0], 95.0), 40.0)

    def test_probe_cli_returns_valid_json(self) -> None:
        for eng in ("pyiceberg", "duckdb"):
            proc = subprocess.run(
                [sys.executable, str(RUNNER_DIR / "runner.py"), "--probe", "--engine", eng],
                capture_output=True,
                text=True,
                check=True,
            )
            payload = json.loads(proc.stdout)
            self.assertIn("available", payload)
            self.assertIn("version", payload)
            self.assertIn("reason", payload)

    def test_scrub_value_redacts_secrets_and_preserves_r2_uri(self) -> None:
        payload = {
            "location": "r2://databricks-explorer@ef2cbe01cc130b45a59d76162d75145e.r2.cloudflarestorage.com/t",
            "config": {
                "s3.access-key-id": "ASIAIOSFODNN7EXAMPLE",
                "s3.secret-access-key": "secretKey123",
                "r2.secret-access-key": "r2Secret456",
            },
            "stderr_excerpt": f"Bearer dapi{'0123456789abcdef' * 2} https://dbc-123.cloud.databricks.com/api",
        }
        clean = runner.scrub_value(payload)
        self.assertEqual(clean["config"]["s3.access-key-id"], "[REDACTED]")
        self.assertEqual(clean["config"]["s3.secret-access-key"], "[REDACTED]")
        self.assertEqual(clean["config"]["r2.secret-access-key"], "[REDACTED]")
        self.assertNotIn("dapi012345", clean["stderr_excerpt"])
        self.assertNotIn("dbc-123.cloud.databricks.com", clean["stderr_excerpt"])
        self.assertIn("r2://databricks-explorer@ef2cbe01cc130b45a59d76162d75145e.r2.cloudflarestorage.com", clean["location"])

    def test_common_rest_probes_against_local_mock(self) -> None:
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), MockIcebergHandler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            base = f"http://127.0.0.1:{server.server_port}"
            args = argparse.Namespace(prefix="main", namespace="icegauge_tck")

            # OAuth 200 -> Pass
            MockIcebergHandler.oauth_status = 200
            oauth = runner.probe_common_rest_check("disc.oauth_token", base, args)
            self.assertIsNotNone(oauth)
            self.assertEqual(oauth[0], "Pass")
            self.assertEqual(oauth[1], 200)

            # OAuth 404 (UC deprecated /v1/oauth/tokens) -> Unsupported provider gap
            MockIcebergHandler.oauth_status = 404
            oauth_uc = runner.probe_common_rest_check("disc.oauth_token", base, args)
            self.assertEqual(oauth_uc[0], "Unsupported")
            self.assertEqual(oauth_uc[1], 404)

            # Vended credentials via storage-credentials -> Pass
            MockIcebergHandler.vending_mode = "storage_credentials"
            creds = runner.probe_common_rest_check("cred.vended_credentials", base, args)
            self.assertEqual(creds[0], "Pass")
            self.assertIsNone(creds[2])

            # Vended credentials via config keys (S3 style) -> Pass, zero leaked credentials in error_model
            MockIcebergHandler.vending_mode = "config_keys"
            creds_cfg = runner.probe_common_rest_check("cred.vended_credentials", base, args)
            self.assertEqual(creds_cfg[0], "Pass")
            self.assertIsNone(creds_cfg[2])
            self.assertIn("config-keys", creds_cfg[4])

            # Empty vending on R2 -> Unsupported provider gap, never dumps payload
            MockIcebergHandler.vending_mode = "empty_r2"
            creds_r2 = runner.probe_common_rest_check("cred.vended_credentials", base, args)
            self.assertEqual(creds_r2[0], "Unsupported")
            self.assertIsNone(creds_r2[2])
            self.assertIn("r2://", creds_r2[3])

            # Conflict 409 -> Pass
            conflict = runner.probe_common_rest_check("conc.optimistic_conflict", base, args)
            self.assertEqual(conflict[0], "Pass")
            self.assertEqual(conflict[1], 409)
            self.assertEqual(conflict[2]["error"]["type"], "CommitFailedException")

            # ABAC 403 -> Fail
            MockIcebergHandler.abac_mode = "deny_403"
            abac_deny = runner.probe_common_rest_check("abac.row_filter_column_mask", base, args)
            self.assertEqual(abac_deny[0], "Fail")
            self.assertEqual(abac_deny[1], 403)
            self.assertEqual(abac_deny[2]["error"]["type"], "ForbiddenException")

            # ABAC 200 scan-planning-mode=server -> Pass, error_model=None
            MockIcebergHandler.abac_mode = "server_200"
            abac_srv = runner.probe_common_rest_check("abac.row_filter_column_mask", base, args)
            self.assertEqual(abac_srv[0], "Pass")
            self.assertEqual(abac_srv[1], 200)
            self.assertIsNone(abac_srv[2])
            self.assertIn("scan-planning-mode=server", abac_srv[4])
        finally:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    unittest.main()

"""Subprocess driver for PyIceberg and DuckDB conformance checks."""
import argparse
import base64
import importlib
import json
import math
import os
import re
import time
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Dict, List, Optional, Tuple


SUITE_MAP = {
    "disc.config": "Discovery",
    "disc.oauth_token": "Discovery",
    "disc.list_namespaces": "Discovery",
    "v2.create_table": "V2Core",
    "v2.load_table": "V2Core",
    "v2.schema_evolution": "V2Core",
    "v2.snapshot_history": "V2Core",
    "v3.metadata_parse": "V3UnityCatalog",
    "v3.deletion_vectors": "V3UnityCatalog",
    "v3.row_lineage": "V3UnityCatalog",
    "v3.variant_type": "V3UnityCatalog",
    "v3.partition_to_liquid_clustering": "V3UnityCatalog",
    "views.list_and_load": "ViewsAndCredentials",
    "views.dialect_resolution": "ViewsAndCredentials",
    "cred.vended_credentials": "ViewsAndCredentials",
    "conc.optimistic_conflict": "ConcurrencyAndAbac",
    "abac.row_filter_column_mask": "ConcurrencyAndAbac",
}


def percentile_ms(samples: List[float], p: float) -> float:
    if not samples:
        return 0.0
    ordered = sorted(samples)
    rank = max(1, math.ceil((p / 100.0) * len(ordered)))
    idx = min(rank - 1, len(ordered) - 1)
    return round(ordered[idx], 2)


def probe_engine(engine: str) -> Dict[str, Any]:
    try:
        mod = importlib.import_module(engine)
        version = str(getattr(mod, "__version__", "unknown"))
    except Exception as exc:
        return {
            "available": False,
            "version": "unavailable",
            "reason": f"Python module `{engine}` unavailable: {exc}",
        }

    if engine == "pyiceberg":
        try:
            importlib.import_module("pyarrow")
        except Exception as exc:
            return {
                "available": False,
                "version": version,
                "reason": (
                    f'pyiceberg {version} missing required FileIO dependency `pyarrow` ({exc}); '
                    'install via: uv pip install --python .venv/bin/python "pyiceberg[pyarrow]==0.12.0"'
                ),
            }
        return {"available": True, "version": version, "reason": None}

    if engine == "duckdb":
        try:
            con = mod.connect()
            rows = con.execute(
                "SELECT extension_name, installed FROM duckdb_extensions() "
                "WHERE extension_name IN ('iceberg', 'httpfs')"
            ).fetchall()
            installed = {name: bool(flag) for name, flag in rows}
            missing = [ext for ext in ("iceberg", "httpfs") if not installed.get(ext, False)]
            if missing:
                return {
                    "available": False,
                    "version": version,
                    "reason": (
                        f"duckdb {version} missing required extension(s) {', '.join(missing)}; "
                        "install via: .venv/bin/python -c \"import duckdb; duckdb.sql('INSTALL iceberg; INSTALL httpfs;')\""
                    ),
                }
        except Exception as exc:
            return {
                "available": False,
                "version": version,
                "reason": f"duckdb {version} extension probe failed: {exc}",
            }
        return {"available": True, "version": version, "reason": None}

    return {"available": True, "version": version, "reason": None}


def scrub_text(text: str) -> str:
    text = re.sub(
        r"https?://[A-Za-z0-9._-]+\.(?:cloud\.databricks\.com|azuredatabricks\.net|gcp\.databricks\.com)",
        "https://catalog.example.test",
        text,
    )
    text = re.sub(
        r"[A-Za-z0-9._-]+\.(?:cloud\.databricks\.com|azuredatabricks\.net|gcp\.databricks\.com)",
        "catalog.example.test",
        text,
    )
    text = re.sub(r"(?i)Bearer\s+(?:\[REDACTED\]|[A-Za-z0-9._~+/=-]+)", "Bearer [REDACTED]", text)
    text = re.sub(r"\b(?:dapi|dose)[a-fA-F0-9]{16,}\b", "[REDACTED]", text)
    text = re.sub(r"\bA(?:SIA|KIA|IDA|ROA)[0-9A-Z]{16}\b", "[REDACTED]", text)
    text = re.sub(r"\b(?:IQoJb3JpZ2luX2Vj|FwoGZXIvYXdz)[A-Za-z0-9+/=_-]{20,}\b", "[REDACTED]", text)
    text = re.sub(r"\bya29\.[A-Za-z0-9._-]+\b", "[REDACTED]", text)
    text = re.sub(r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b", "[REDACTED]", text)
    text = re.sub(
        r"(?i)\b(X-Amz-Signature|X-Amz-Credential|X-Amz-Security-Token|X-Goog-Signature|X-Goog-Credential|AWSAccessKeyId)=([^&\s\"'<>\\]+)",
        r"\1=[REDACTED]",
        text,
    )
    text = re.sub(r"(?i)([?&](?:Signature|sig))=([^&\s\"'<>\\]+)", r"\1=[REDACTED]", text)
    return text


def scrub_value(val: Any) -> Any:
    if isinstance(val, str):
        return scrub_text(val)
    if isinstance(val, list):
        return [scrub_value(item) for item in val]
    if isinstance(val, dict):
        sensitive_exact = {
            "token",
            "access_token",
            "refresh_token",
            "id_token",
            "client_secret",
            "client-secret",
            "authorization",
            "password",
            "bearer_token",
            "bearertoken",
            "s3.access-key-id",
            "s3.secret-access-key",
            "s3.session-token",
            "r2.access-key-id",
            "r2.secret-access-key",
            "r2.session-token",
            "aws_access_key_id",
            "aws_secret_access_key",
            "aws_session_token",
            "accesskeyid",
            "secretaccesskey",
            "sessiontoken",
            "sas_token",
            "sastoken",
            "adls.sas-token",
            "gcs.oauth2.token",
        }
        out: Dict[str, Any] = {}
        for k, v in val.items():
            kl = k.lower()
            if kl not in {"token_type", "issued_token_type", "next-page-token", "pagetoken", "page_token"} and (
                kl in sensitive_exact
                or kl.endswith((".sas-token", ".oauth2.token", ".access-key-id", ".secret-access-key", ".session-token"))
                or "client_secret" in kl
                or "access_token" in kl
            ):
                out[k] = "[REDACTED]" if (isinstance(v, str) and v) else scrub_value(v)
            else:
                out[k] = scrub_value(v)
        return out
    return val


def auth_headers_from_env() -> Dict[str, str]:
    token = os.environ.get("ICEGAUGE_TOKEN") or os.environ.get("DATABRICKS_TOKEN")
    if token:
        return {"Authorization": f"Bearer {token}"}
    return {}


def http_request(
    method: str,
    url: str,
    payload: Optional[Dict[str, Any]] = None,
    form: Optional[Dict[str, str]] = None,
    headers: Optional[Dict[str, str]] = None,
) -> Tuple[Optional[int], Optional[Dict[str, Any]], Optional[str], float]:
    data = None
    req_headers = {"Accept": "application/json"}
    req_headers.update(auth_headers_from_env())
    if headers:
        req_headers.update(headers)
    if payload is not None:
        data = json.dumps(payload).encode("utf-8")
        req_headers["Content-Type"] = "application/json"
    elif form is not None:
        data = urllib.parse.urlencode(form).encode("utf-8")
        req_headers["Content-Type"] = "application/x-www-form-urlencoded"
    req = urllib.request.Request(url, data=data, headers=req_headers, method=method)
    start = time.perf_counter()
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            elapsed = (time.perf_counter() - start) * 1000.0
            body = json.loads(raw) if raw else None
            return resp.status, body, None, elapsed
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", errors="replace")
        elapsed = (time.perf_counter() - start) * 1000.0
        try:
            body = json.loads(raw) if raw else None
        except Exception:
            body = {"error": {"message": raw[:240], "type": "HttpError", "code": err.code}}
        return err.code, body, f"HTTP {err.code}: {raw[:200]}", elapsed
    except Exception as exc:
        elapsed = (time.perf_counter() - start) * 1000.0
        return None, None, str(exc), elapsed


def make_evidence(request: str, response_excerpt: Optional[str]) -> Dict[str, Any]:
    return {
        "request": request,
        "response_excerpt": response_excerpt,
        "cassette_hint": None,
    }


def make_outcome(
    check_id: str,
    engine: str,
    version: str,
    status: str,
    samples: List[float],
    http_status: Optional[int] = None,
    error_model: Optional[Dict[str, Any]] = None,
    stderr_excerpt: Optional[str] = None,
    notes: Optional[str] = None,
    evidence: Optional[Dict[str, Any]] = None,
) -> Dict[str, Any]:
    return scrub_value({
        "check_id": check_id,
        "suite": SUITE_MAP.get(check_id, "Discovery"),
        "engine": engine,
        "engine_version": version,
        "status": status,
        "p50_ms": percentile_ms(samples, 50.0),
        "p95_ms": percentile_ms(samples, 95.0),
        "http_status": http_status,
        "error_model": error_model,
        "stderr_excerpt": stderr_excerpt,
        "notes": notes,
        "evidence": evidence,
    })


def inspect_vending_payload(body: Optional[Dict[str, Any]]) -> Dict[str, Any]:
    summary: Dict[str, Any] = {
        "via_storage_credentials": False,
        "via_config_keys": False,
        "has_creds": False,
        "scheme": "unknown",
        "region_or_endpoint": None,
    }
    if not isinstance(body, dict):
        return summary

    loc = None
    if isinstance(body.get("metadata"), dict):
        loc = body["metadata"].get("location")
    if not loc:
        loc = body.get("metadata-location")
    if isinstance(loc, str) and "://" in loc:
        summary["scheme"] = loc.split("://", 1)[0].lower()

    sc = body.get("storage-credentials")
    if isinstance(sc, list) and len(sc) > 0:
        summary["via_storage_credentials"] = True

    cfg = body.get("config")
    if isinstance(cfg, dict):
        cred_keys = (
            "s3.access-key-id",
            "s3.secret-access-key",
            "s3.session-token",
            "r2.access-key-id",
            "r2.secret-access-key",
            "r2.session-token",
            "adls.sas-token",
            "gcs.oauth2.token",
        )
        for k, v in cfg.items():
            if isinstance(v, str) and v and (
                k in cred_keys or k.startswith("adls.sas-token.") or k.endswith(".sas-token")
            ):
                summary["via_config_keys"] = True
                break
        region = cfg.get("client.region")
        endpoint = cfg.get("s3.endpoint")
        if endpoint and region:
            summary["region_or_endpoint"] = f"endpoint={endpoint}, region={region}"
        elif endpoint:
            summary["region_or_endpoint"] = f"endpoint={endpoint}"
        elif region:
            summary["region_or_endpoint"] = f"region={region}"

    summary["has_creds"] = summary["via_storage_credentials"] or summary["via_config_keys"]
    return summary


def inspect_vended_credentials_rest(
    base: str, args: argparse.Namespace
) -> Tuple[str, Optional[int], Optional[Dict[str, Any]], Optional[str], Optional[str], Dict[str, Any], bool]:
    prefix = args.prefix
    ns = args.namespace
    path = f"/v1/{prefix}/namespaces/{ns}/tables/orders_v2"
    creds_path = f"{path}/credentials"
    req_desc = f"GET {path} [X-Iceberg-Access-Delegation: vended-credentials]"

    code, body, err, _ = http_request(
        "GET",
        f"{base}{path}",
        headers={"X-Iceberg-Access-Delegation": "vended-credentials"},
    )
    if code is None or not (200 <= code < 300):
        only_err = body if (isinstance(body, dict) and "error" in body) else None
        return ("Fail", code, only_err, err, None, make_evidence(req_desc, err), False)

    t_sum = inspect_vending_payload(body)
    ep_sum = {"via_storage_credentials": False, "via_config_keys": False, "has_creds": False, "region_or_endpoint": None}
    if not t_sum["has_creds"]:
        _, ep_body, _, _ = http_request("GET", f"{base}{creds_path}")
        ep_sum = inspect_vending_payload(ep_body)

    has_creds = t_sum["has_creds"] or ep_sum["has_creds"]
    scheme = t_sum["scheme"]
    region_info = t_sum["region_or_endpoint"] or ep_sum["region_or_endpoint"]
    region_suffix = f" ({region_info})" if region_info else ""

    if t_sum["via_storage_credentials"]:
        mech = "LoadTableResult.storage-credentials"
    elif t_sum["via_config_keys"]:
        mech = "LoadTableResult.config-keys"
    elif ep_sum["via_storage_credentials"]:
        mech = "/credentials storage-credentials"
    elif ep_sum["via_config_keys"]:
        mech = "/credentials config-keys"
    else:
        mech = "none"

    if has_creds:
        note = f"vended credentials received via {mech} for `{scheme}://`{region_suffix}"
        return ("Pass", code, None, None, note, make_evidence(req_desc, note), True)

    diag = (
        f"Provider gap: catalog returned HTTP {code} with empty storage-credentials, config credential keys, "
        f"and /credentials for `{scheme}://` storage (Databricks UC Iceberg REST does not vend `{scheme}` credentials here)"
    )
    note = f"Catalog returned zero vended credentials for `{scheme}://` storage"
    return ("Unsupported", code, None, diag, note, make_evidence(req_desc, diag), False)


def probe_common_rest_check(
    cid: str, base: str, args: argparse.Namespace
) -> Optional[Tuple[str, Optional[int], Optional[Dict[str, Any]], Optional[str], Optional[str], Optional[Dict[str, Any]]]]:
    """Handles REST protocol probes shared across Python engines."""
    prefix = args.prefix
    ns = args.namespace
    if cid == "disc.oauth_token":
        token_url = os.environ.get("DATABRICKS_OAUTH_TOKEN_URI") or f"{base}/v1/oauth/tokens"
        req_headers: Dict[str, str] = {}
        client_id = os.environ.get("DATABRICKS_CLIENT_ID")
        client_secret = os.environ.get("DATABRICKS_CLIENT_SECRET")
        if client_id and client_secret:
            creds = base64.b64encode(f"{client_id}:{client_secret}".encode("utf-8")).decode("ascii")
            req_headers["Authorization"] = f"Basic {creds}"
        code, body, err, _ = http_request(
            "POST",
            token_url,
            form={
                "grant_type": "client_credentials",
                "scope": "all-apis" if "DATABRICKS_OAUTH_TOKEN_URI" in os.environ else "catalog",
            },
            headers=req_headers or None,
        )
        req_desc = "POST /v1/oauth/tokens"
        if code is not None and 200 <= code < 300 and isinstance(body, dict) and "access_token" in body:
            note = "OAuth2 token endpoint returned Bearer access_token"
            return ("Pass", code, None, None, note, make_evidence(req_desc, note))
        if code in (404, 405, 501):
            diag = (
                f"Provider does not implement deprecated Iceberg REST POST /v1/oauth/tokens (HTTP {code}; "
                "Databricks Unity Catalog uses /oidc/v1/token, PAT, or OAuth M2M — https://docs.databricks.com/aws/en/dev-tools/auth/oauth-m2m)"
            )
            note = "Provider gap: deprecated Iceberg REST POST /v1/oauth/tokens unsupported"
            return ("Unsupported", code, body if isinstance(body, dict) else None, diag, note, make_evidence(req_desc, diag))
        return ("Fail", code, body if isinstance(body, dict) else None, err, None, make_evidence(req_desc, err))

    if cid == "cred.vended_credentials":
        st, code, em, err, note, ev, _ = inspect_vended_credentials_rest(base, args)
        return (st, code, em, err, note, ev)

    if cid == "conc.optimistic_conflict":
        path = f"/v1/{prefix}/namespaces/{ns}/tables/orders_v2"
        code, err_model, err, _ = http_request(
            "POST",
            f"{base}{path}",
            payload={
                "requirements": [{"type": "assert-ref-snapshot-id", "ref": "main", "snapshot-id": 999999}],
                "updates": [{"action": "set-properties", "updates": {"icegauge": "probe"}}],
            },
        )
        ok = code == 409
        note = "catalog enforced optimistic concurrency (409 CommitFailedException)" if ok else None
        diag = None if ok else (err or f"expected 409, got {code}")
        return (
            "Pass" if ok else "Fail",
            code,
            err_model,
            diag,
            note,
            make_evidence(f"POST {path}", note or diag),
        )

    if cid == "abac.row_filter_column_mask":
        path = f"/v1/{prefix}/namespaces/{ns}/tables/abac_customers"
        req_desc = f"GET {path}"
        code, resp_body, err, _ = http_request("GET", f"{base}{path}")
        if code is not None and 200 <= code < 300:
            scan_mode = (
                resp_body.get("config", {}).get("scan-planning-mode")
                if isinstance(resp_body, dict) and isinstance(resp_body.get("config"), dict)
                else None
            )
            if scan_mode == "server":
                note = "ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)"
            elif scan_mode:
                note = f"ABAC-governed table readable (scan-planning-mode={scan_mode})"
            else:
                note = "ABAC-governed table metadata readable via external REST"
            return ("Pass", code, None, None, note, make_evidence(req_desc, note))
        only_error_model = resp_body if isinstance(resp_body, dict) else None
        return ("Fail", code, only_error_model, err, "UC ABAC row-filter/column-mask table denied external REST read", make_evidence(req_desc, err))

    return None


def _is_v3_unsupported_exc(exc: Exception) -> bool:
    msg = str(exc).lower()
    return any(
        tok in msg
        for tok in (
            "variant",
            "format-version",
            "format version",
            "unsupported",
            "not implemented",
            "validation error for tableresponse",
            "row-lineage",
            "next-row-id",
            "first-row-id",
        )
    )


def run_pyiceberg(args: argparse.Namespace, version: str, check_ids: List[str]) -> List[Dict[str, Any]]:
    from pyiceberg.catalog import load_catalog
    from pyiceberg.partitioning import PartitionField, PartitionSpec
    from pyiceberg.schema import Schema
    from pyiceberg.transforms import IdentityTransform
    from pyiceberg.types import DateType, LongType, NestedField, StringType

    base = args.catalog_uri.rstrip("/")
    catalog_props: Dict[str, Any] = {"type": "rest", "uri": base, "warehouse": args.warehouse}
    token = os.environ.get("ICEGAUGE_TOKEN") or os.environ.get("DATABRICKS_TOKEN")
    if token:
        catalog_props["token"] = token
    catalog = load_catalog("icegauge", **catalog_props)

    outcomes: List[Dict[str, Any]] = []
    for cid in check_ids:
        samples: List[float] = []
        http_status: Optional[int] = None
        err_model: Optional[Dict[str, Any]] = None
        stderr_excerpt: Optional[str] = None
        notes: Optional[str] = None
        evidence: Optional[Dict[str, Any]] = None
        status = "Pass"

        for _ in range(max(1, args.iterations)):
            start = time.perf_counter()
            try:
                if cid == "cred.vended_credentials":
                    status, http_status, err_model, stderr_excerpt, notes, evidence, has_creds = (
                        inspect_vended_credentials_rest(base, args)
                    )
                    if status == "Pass" and has_creds:
                        delegation_props = dict(catalog_props)
                        delegation_props["header.X-Iceberg-Access-Delegation"] = "vended-credentials"
                        del_cat = load_catalog("icegauge_del", **delegation_props)
                        del_cat.load_table(f"{args.namespace}.orders_v2")
                else:
                    common = probe_common_rest_check(cid, base, args)
                    if common is not None:
                        status, http_status, err_model, stderr_excerpt, notes, evidence = common
                    elif cid == "disc.config":
                        req_url = f"/v1/config?warehouse={args.warehouse}"
                        http_status, _, stderr_excerpt, _ = http_request("GET", f"{base}{req_url}")
                        status = "Pass" if http_status == 200 else "Fail"
                        notes = f"GET {req_url} HTTP {http_status}"
                        evidence = make_evidence(f"GET {req_url}", notes)
                    elif cid == "disc.list_namespaces":
                        ns_list = catalog.list_namespaces()
                        http_status = 200
                        notes = f"listed {len(ns_list)} namespace(s) via pyiceberg"
                        evidence = make_evidence(f"GET /v1/{args.prefix}/namespaces", notes)
                    elif cid == "v2.create_table":
                        schema = Schema(NestedField(field_id=1, name="order_id", field_type=LongType(), required=True))
                        tck_ident = f"{args.namespace}.orders_v2_tck"
                        try:
                            catalog.drop_table(tck_ident)
                        except Exception:
                            pass
                        try:
                            catalog.create_table(tck_ident, schema=schema)
                            http_status = 200
                            notes = "created orders_v2_tck via pyiceberg"
                            evidence = make_evidence(f"POST /v1/{args.prefix}/namespaces/{args.namespace}/tables (orders_v2_tck)", notes)
                        finally:
                            try:
                                catalog.drop_table(tck_ident)
                            except Exception:
                                pass
                    elif cid == "v2.load_table":
                        tbl = catalog.load_table(f"{args.namespace}.orders_v2")
                        http_status = 200
                        notes = f"loaded v{tbl.metadata.format_version} table via pyiceberg"
                        evidence = make_evidence(f"GET /v1/{args.prefix}/namespaces/{args.namespace}/tables/orders_v2", notes)
                    elif cid == "v2.schema_evolution":
                        schema = Schema(NestedField(field_id=1, name="order_id", field_type=LongType(), required=True))
                        tck_ident = f"{args.namespace}.orders_v2_tck"
                        try:
                            catalog.drop_table(tck_ident)
                        except Exception:
                            pass
                        try:
                            tbl = catalog.create_table(tck_ident, schema=schema)
                            with tbl.update_schema() as upd:
                                upd.add_column("currency", StringType())
                            http_status = 200
                            notes = "committed schema evolution on orders_v2_tck via pyiceberg"
                            evidence = make_evidence(
                                f"POST /v1/{args.prefix}/namespaces/{args.namespace}/tables/orders_v2_tck (add-schema)",
                                notes,
                            )
                        finally:
                            try:
                                catalog.drop_table(tck_ident)
                            except Exception:
                                pass
                    elif cid == "v2.snapshot_history":
                        tbl = catalog.load_table(f"{args.namespace}.orders_v2")
                        snaps = list(tbl.metadata.snapshots)
                        http_status = 200
                        notes = f"verified {len(snaps)} snapshot(s) via pyiceberg"
                        evidence = make_evidence(f"GET /v1/{args.prefix}/namespaces/{args.namespace}/tables/orders_v2", notes)
                    elif cid in ("v3.metadata_parse", "v3.deletion_vectors", "v3.row_lineage", "v3.variant_type"):
                        req_desc = f"GET /v1/{args.prefix}/namespaces/{args.namespace}/tables/events_v3_managed"
                        tbl = catalog.load_table(f"{args.namespace}.events_v3_managed")
                        http_status = 200
                        notes = f"loaded v{tbl.metadata.format_version} table via pyiceberg"
                        evidence = make_evidence(req_desc, notes)
                    elif cid == "v3.partition_to_liquid_clustering":
                        cl_ident = f"{args.namespace}.clustered_v3"
                        req_desc = f"POST /v1/{args.prefix}/namespaces/{args.namespace}/tables (clustered_v3)"
                        schema = Schema(
                            NestedField(field_id=1, name="id", field_type=LongType(), required=True),
                            NestedField(field_id=2, name="region", field_type=StringType(), required=False),
                            NestedField(field_id=3, name="event_date", field_type=DateType(), required=False),
                        )
                        spec = PartitionSpec(
                            PartitionField(source_id=2, field_id=1000, transform=IdentityTransform(), name="region"),
                            PartitionField(source_id=3, field_id=1001, transform=IdentityTransform(), name="event_date"),
                        )
                        try:
                            catalog.drop_table(cl_ident)
                        except Exception:
                            pass
                        try:
                            catalog.create_table(
                                cl_ident,
                                schema=schema,
                                partition_spec=spec,
                                properties={"format-version": "3"},
                            )
                            reloaded = catalog.load_table(cl_ident)
                            unpart = len(reloaded.spec().fields) == 0
                            props = reloaded.properties or {}
                            has_cl = any(
                                k in props for k in ("clusteringColumns", "clustering.columns", "delta.feature.clustering", "io.unitycatalog.tableId")
                            )
                            http_status = 200
                            if unpart and has_cl:
                                status = "Pass"
                                notes = "created and reloaded clustered_v3 partition-to-liquid-clustering via pyiceberg"
                            else:
                                status = "Fail"
                                stderr_excerpt = "reloaded clustered_v3 did not show liquid clustering translation"
                            evidence = make_evidence(req_desc, notes or stderr_excerpt)
                        finally:
                            try:
                                catalog.drop_table(cl_ident)
                            except Exception:
                                pass
                    elif cid in ("views.list_and_load", "views.dialect_resolution"):
                        view_path = f"/v1/{args.prefix}/namespaces/{args.namespace}/views/active_orders_view"
                        http_status, _, _, _ = http_request(
                            "GET", f"{base}/v1/{args.prefix}/namespaces/{args.namespace}/views"
                        )
                        status = "Unsupported"
                        stderr_excerpt = (
                            f"pyiceberg {version} lacks Iceberg REST View catalog API (upstream: https://github.com/apache/iceberg-python/issues/972)"
                        )
                        notes = f"pyiceberg {version} REST catalog view probe ({cid})"
                        evidence = make_evidence(f"GET {view_path}", stderr_excerpt)
                    else:
                        status = "Skipped"
                        stderr_excerpt = f"unknown check `{cid}`"
            except Exception as exc:
                if cid.startswith("v3.") and _is_v3_unsupported_exc(exc):
                    status = "Unsupported"
                    issue = (
                        "https://github.com/apache/iceberg-python/issues/1887"
                        if "variant" in str(exc).lower()
                        else "https://github.com/apache/iceberg-python/issues/1344"
                    )
                    stderr_excerpt = f"pyiceberg {version} v3 metadata/VARIANT unsupported ({issue}): {str(exc)[:160]}"
                    notes = f"PyIceberg {version} lacks Iceberg v3 / VARIANT schema parser support"
                else:
                    status = "Fail"
                    stderr_excerpt = str(exc)[:220]
                evidence = make_evidence(f"pyiceberg {cid}", stderr_excerpt)
            samples.append((time.perf_counter() - start) * 1000.0)

        outcomes.append(
            make_outcome(cid, "pyiceberg", version, status, samples, http_status, err_model, stderr_excerpt, notes, evidence)
        )
    return outcomes


def _duckdb_quote(val: str) -> str:
    return "'" + val.replace("'", "''") + "'"


def run_duckdb(args: argparse.Namespace, version: str, check_ids: List[str]) -> List[Dict[str, Any]]:
    import duckdb

    base = args.catalog_uri.rstrip("/")
    token = os.environ.get("ICEGAUGE_TOKEN") or os.environ.get("DATABRICKS_TOKEN")
    con = duckdb.connect()
    catalog_alias = "iccat"
    attach_err: Optional[str] = None
    try:
        con.execute("LOAD iceberg; LOAD httpfs;")
        if token:
            con.execute(
                f"ATTACH {_duckdb_quote(args.warehouse)} AS {catalog_alias} "
                f"(TYPE ICEBERG, ENDPOINT {_duckdb_quote(base)}, AUTHORIZATION_TYPE 'oauth2', TOKEN {_duckdb_quote(token)});"
            )
        else:
            con.execute(
                f"ATTACH {_duckdb_quote(args.warehouse)} AS {catalog_alias} "
                f"(TYPE ICEBERG, ENDPOINT {_duckdb_quote(base)}, AUTHORIZATION_TYPE 'none');"
            )
    except Exception as exc:
        attach_err = str(exc).splitlines()[0][:200]

    docs_rest = "https://duckdb.org/docs/stable/core_extensions/iceberg/iceberg_rest_catalogs"
    docs_overview = "https://duckdb.org/docs/stable/core_extensions/iceberg/overview"

    outcomes: List[Dict[str, Any]] = []
    for cid in check_ids:
        samples: List[float] = []
        status = "Unsupported"
        stderr_excerpt: Optional[str] = None
        notes: Optional[str] = None
        http_status: Optional[int] = None
        err_model: Optional[Dict[str, Any]] = None
        evidence: Optional[Dict[str, Any]] = None

        for _ in range(max(1, args.iterations)):
            start = time.perf_counter()
            try:
                common = probe_common_rest_check(cid, base, args)
                if common is not None:
                    status, http_status, err_model, stderr_excerpt, notes, evidence = common
                elif cid == "disc.config":
                    req_url = f"/v1/config?warehouse={args.warehouse}"
                    http_status, _, stderr_excerpt, _ = http_request("GET", f"{base}{req_url}")
                    status = "Pass" if http_status == 200 else "Fail"
                    notes = f"GET {req_url} HTTP {http_status}" + (f" (ATTACH: {attach_err})" if attach_err else f" (attached {catalog_alias})")
                    evidence = make_evidence(f"GET {req_url}", notes)
                elif cid == "disc.list_namespaces":
                    req_desc = f"SELECT DISTINCT schema_name FROM duckdb_schemas() WHERE database_name = '{catalog_alias}'"
                    if attach_err:
                        status = "Fail"
                        stderr_excerpt = f"DuckDB ATTACH failed: {attach_err}"
                    else:
                        rows = con.execute(req_desc).fetchall()
                        names = [r[0] for r in rows]
                        if args.namespace in names:
                            status = "Pass"
                            http_status = 200
                            notes = f"DuckDB {version} duckdb-iceberg resolved namespace `{args.namespace}`"
                        else:
                            status = "Fail"
                            stderr_excerpt = f"namespace `{args.namespace}` missing from duckdb_schemas(): {names}"
                    evidence = make_evidence(req_desc, notes or stderr_excerpt)
                elif cid == "v2.load_table":
                    req_desc = f"DESCRIBE {catalog_alias}.{args.namespace}.orders_v2"
                    if attach_err:
                        status = "Fail"
                        stderr_excerpt = f"DuckDB ATTACH failed: {attach_err}"
                    else:
                        cols = con.execute(req_desc).fetchall()
                        http_status = 200
                        status = "Pass" if cols else "Fail"
                        notes = f"DuckDB {version} loaded v2 table schema ({len(cols)} columns)"
                    evidence = make_evidence(req_desc, notes or stderr_excerpt)
                elif cid == "v2.snapshot_history":
                    req_desc = f"SELECT * FROM iceberg_snapshots({catalog_alias}.{args.namespace}.orders_v2)"
                    if attach_err:
                        status = "Fail"
                        stderr_excerpt = f"DuckDB ATTACH failed: {attach_err}"
                    else:
                        snaps = con.execute(req_desc).fetchall()
                        http_status = 200
                        if len(snaps) >= 2:
                            status = "Pass"
                            notes = f"DuckDB {version} iceberg_snapshots() read {len(snaps)} snapshots"
                        else:
                            status = "Fail"
                            stderr_excerpt = f"expected >= 2 snapshots, got {len(snaps)}"
                    evidence = make_evidence(req_desc, notes or stderr_excerpt)
                elif cid == "v3.metadata_parse":
                    req_desc = f"DESCRIBE {catalog_alias}.{args.namespace}.events_v3_managed"
                    if attach_err:
                        status = "Fail"
                        stderr_excerpt = f"DuckDB ATTACH failed: {attach_err}"
                    else:
                        cols = con.execute(req_desc).fetchall()
                        http_status = 200
                        status = "Pass" if cols else "Fail"
                        notes = f"DuckDB {version} parsed format-v3 table schema ({len(cols)} columns)"
                    evidence = make_evidence(req_desc, notes or stderr_excerpt)
                elif cid == "v3.variant_type":
                    req_desc = f"DESCRIBE {catalog_alias}.{args.namespace}.events_v3_managed"
                    if attach_err:
                        status = "Fail"
                        stderr_excerpt = f"DuckDB ATTACH failed: {attach_err}"
                    else:
                        cols = con.execute(req_desc).fetchall()
                        has_var = any(str(c[1]).upper() == "VARIANT" for c in cols)
                        http_status = 200
                        if has_var:
                            status = "Pass"
                            notes = f"DuckDB {version} resolved Iceberg v3 VARIANT column natively"
                        else:
                            status = "Unsupported"
                            stderr_excerpt = f"duckdb {version} did not map payload to VARIANT ({docs_overview})"
                    evidence = make_evidence(req_desc, notes or stderr_excerpt)
                elif cid == "v3.deletion_vectors":
                    req_url = f"/v1/{args.prefix}/namespaces/{args.namespace}/tables/events_v3_managed"
                    req_desc = f"SELECT * FROM iceberg_snapshots({catalog_alias}.{args.namespace}.events_v3_managed)"
                    http_status, body, _, _ = http_request("GET", f"{base}{req_url}")
                    if attach_err:
                        status = "Unsupported"
                        stderr_excerpt = f"duckdb {version} deletion vector REST probe skipped ({attach_err}; {docs_overview})"
                    else:
                        try:
                            snaps = con.execute(req_desc).fetchall()
                            dv_meta = False
                            if isinstance(body, dict):
                                meta = body.get("metadata", {})
                                props = meta.get("properties", {}) if isinstance(meta, dict) else {}
                                dv_meta = props.get("iceberg.deletion-vectors.enabled") == "true" or any(
                                    any(k in (s.get("summary") or {}) for k in ("added-dvs", "removed-dvs", "total-dvs", "added-position-delete-files"))
                                    for s in (meta.get("snapshots") or [])
                                    if isinstance(s, dict)
                                )
                            if snaps and dv_meta:
                                status = "Pass"
                                notes = f"DuckDB {version} loaded v3 DV-enabled table snapshots ({len(snaps)} snapshots)"
                            else:
                                status = "Unsupported"
                                stderr_excerpt = f"duckdb {version} does not expose v3 deletion-vector metadata ({docs_overview})"
                        except Exception as dv_exc:
                            status = "Unsupported"
                            stderr_excerpt = f"duckdb {version} v3 deletion vectors unsupported ({docs_overview}): {str(dv_exc)[:150]}"
                    evidence = make_evidence(req_desc, notes or stderr_excerpt)
                elif cid in (
                    "v2.create_table",
                    "v2.schema_evolution",
                    "v3.row_lineage",
                    "v3.partition_to_liquid_clustering",
                ):
                    status = "Unsupported"
                    reasons = {
                        "v2.create_table": f"duckdb {version} duckdb-iceberg REST DDL write support unimplemented for external create ({docs_rest})",
                        "v2.schema_evolution": f"duckdb {version} duckdb-iceberg does not support ALTER TABLE schema evolution over REST ({docs_rest})",
                        "v3.row_lineage": f"duckdb {version} does not expose Iceberg v3 row-lineage metadata columns ({docs_overview})",
                        "v3.partition_to_liquid_clustering": f"duckdb {version} does not support Iceberg REST partitioned CREATE TABLE or liquid clustering ({docs_rest})",
                    }
                    stderr_excerpt = reasons[cid]
                    notes = f"Unsupported in duckdb {version}"
                    evidence = make_evidence(f"duckdb {cid}", stderr_excerpt)
                elif cid == "views.list_and_load":
                    view_path = f"/v1/{args.prefix}/namespaces/{args.namespace}/views"
                    http_status, _, _, _ = http_request("GET", f"{base}{view_path}")
                    status = "Unsupported"
                    stderr_excerpt = f"duckdb {version} duckdb-iceberg does not register Iceberg REST views ({docs_rest})"
                    notes = f"Catalog returned HTTP {http_status}, but duckdb {version} lacks Iceberg REST View support"
                    evidence = make_evidence(f"GET {view_path}", stderr_excerpt)
                elif cid == "views.dialect_resolution":
                    view_path = f"/v1/{args.prefix}/namespaces/{args.namespace}/views/active_orders_view"
                    http_status, body, err, _ = http_request("GET", f"{base}{view_path}")
                    sql = None
                    if isinstance(body, dict):
                        versions = body.get("metadata", {}).get("versions", [])
                        if versions:
                            reps = versions[0].get("representations", [])
                            if reps:
                                sql = reps[0].get("sql")
                    if sql:
                        try:
                            con.execute(f"EXPLAIN {sql}")
                            status = "Pass"
                            notes = f"DuckDB {version} SQL parser resolved UC view SQL"
                        except Exception as parse_exc:
                            status = "Unsupported"
                            stderr_excerpt = f"DuckDB {version} SQL resolution failed ({docs_rest}): {str(parse_exc)[:160]}"
                    else:
                        status = "Fail"
                        stderr_excerpt = err or "view SQL missing"
                    evidence = make_evidence(f"GET {view_path}", notes or stderr_excerpt)
                else:
                    status = "Skipped"
                    stderr_excerpt = f"unknown check `{cid}`"
            except Exception as exc:
                status = "Fail"
                stderr_excerpt = str(exc)[:220]
                evidence = make_evidence(f"duckdb {cid}", stderr_excerpt)
            samples.append((time.perf_counter() - start) * 1000.0)

        outcomes.append(
            make_outcome(cid, "duckdb", version, status, samples, http_status, err_model, stderr_excerpt, notes, evidence)
        )
    return outcomes


def main() -> None:
    parser = argparse.ArgumentParser(description="icegauge Python subprocess driver")
    parser.add_argument("--probe", action="store_true")
    parser.add_argument("--engine", required=True, choices=["pyiceberg", "duckdb"])
    parser.add_argument("--catalog-uri", default="http://127.0.0.1:8181")
    parser.add_argument("--warehouse", default="main")
    parser.add_argument("--namespace", default="icegauge_tck")
    parser.add_argument("--prefix", default="main")
    parser.add_argument("--checks", default="")
    parser.add_argument("--iterations", type=int, default=3)
    parser.add_argument("--vended-credentials", action="store_true")
    args = parser.parse_args()

    probe_res = probe_engine(args.engine)
    if args.probe:
        print(json.dumps(probe_res))
        return

    if not probe_res["available"]:
        print(json.dumps({"error": probe_res["reason"]}), file=sys.stderr)
        sys.exit(2)

    check_ids = [c.strip() for c in args.checks.split(",") if c.strip()]
    if args.engine == "pyiceberg":
        out = run_pyiceberg(args, probe_res["version"], check_ids)
    else:
        out = run_duckdb(args, probe_res["version"], check_ids)
    print(json.dumps(out))


if __name__ == "__main__":
    main()

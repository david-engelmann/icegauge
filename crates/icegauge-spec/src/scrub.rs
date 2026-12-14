//! Single-source-of-truth scrubbing and leak verification for HTTP cassettes,
//! conformance reports (JSON, Markdown, HTML), headers, query strings, and free-form logs.

use crate::report::{CheckEvidence, CheckOutcome, ConformanceReport};
use regex::Regex;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

/// Replacement hostname used for scrubbed Databricks workspace URLs.
pub const SCRUBBED_HOST: &str = "catalog.example.test";
/// Replacement origin used for scrubbed Databricks workspace URLs.
pub const SCRUBBED_ORIGIN: &str = "https://catalog.example.test";

/// Scrubs an HTTP header value based on header name and content patterns.
pub fn scrub_header_value(key: &str, value: &str) -> String {
    let lower = key.to_ascii_lowercase();
    let is_safe_iceberg_header = matches!(
        lower.as_str(),
        "x-iceberg-access-delegation"
            | "content-type"
            | "accept"
            | "x-request-id"
            | "x-client-version"
            | "user-agent"
            | "host"
    );

    if !is_safe_iceberg_header
        && (lower == "authorization"
            || lower == "proxy-authorization"
            || lower == "cookie"
            || lower == "set-cookie"
            || lower == "x-databricks-org-id"
            || lower.contains("token")
            || lower.contains("secret")
            || lower.contains("key")
            || lower.contains("credential")
            || lower.contains("signature")
            || lower.contains("sas"))
    {
        return "[REDACTED]".to_string();
    }

    scrub_text(value)
}

/// Scrubs all headers in a sorted map.
pub fn scrub_headers(headers: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    headers
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), scrub_header_value(k, v)))
        .collect()
}

fn is_object_store_authority(full_text: &str, match_start: usize, matched: &str) -> bool {
    let lower = matched.to_ascii_lowercase();
    if lower.ends_with(".r2.cloudflarestorage.com")
        || lower.ends_with(".dfs.core.windows.net")
        || lower.ends_with(".blob.core.windows.net")
        || lower.ends_with(".example.test")
    {
        return true;
    }
    let before = &full_text[..match_start];
    let token_prefix = before
        .rsplit(|c: char| {
            c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '(' | '[' | ',' | '=')
        })
        .next()
        .unwrap_or("");
    token_prefix.contains("://")
}

fn scrub_emails(input: &str) -> String {
    static EMAIL_RE: OnceLock<Regex> = OnceLock::new();
    let email_re = EMAIL_RE
        .get_or_init(|| Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b").unwrap());

    let mut out = String::with_capacity(input.len());
    let mut last = 0;
    for m in email_re.find_iter(input) {
        if is_object_store_authority(input, m.start(), m.as_str()) {
            continue;
        }
        out.push_str(&input[last..m.start()]);
        out.push_str("[REDACTED-EMAIL]");
        last = m.end();
    }
    out.push_str(&input[last..]);
    out
}

/// Scrubs Databricks workspace hostnames, Bearer tokens, Databricks PATs (`dapi...`)
/// and SP OAuth secrets (`dose...`), AWS access keys & STS session tokens, GCS OAuth tokens,
/// JWTs, signed URL parameters (`X-Amz-*`, `X-Goog-*`, `sig=`, `Signature=`), inline
/// secret key/value strings, and email addresses while preserving object-store authority URIs.
pub fn scrub_text(input: &str) -> String {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    static HOST_RE: OnceLock<Regex> = OnceLock::new();
    static BEARER_RE: OnceLock<Regex> = OnceLock::new();
    static DAPI_RE: OnceLock<Regex> = OnceLock::new();
    static DOSE_RE: OnceLock<Regex> = OnceLock::new();
    static AWS_KEY_RE: OnceLock<Regex> = OnceLock::new();
    static AWS_STS_RE: OnceLock<Regex> = OnceLock::new();
    static GCS_RE: OnceLock<Regex> = OnceLock::new();
    static JWT_RE: OnceLock<Regex> = OnceLock::new();
    static AMZ_GOOG_QP_RE: OnceLock<Regex> = OnceLock::new();
    static SIG_QP_RE: OnceLock<Regex> = OnceLock::new();
    static INLINE_KV_RE: OnceLock<Regex> = OnceLock::new();

    let url_re = URL_RE.get_or_init(|| {
        Regex::new(
            r"https?://[A-Za-z0-9._-]+\.(?:cloud\.databricks\.com|azuredatabricks\.net|gcp\.databricks\.com)",
        )
        .unwrap()
    });
    let host_re = HOST_RE.get_or_init(|| {
        Regex::new(
            r"[A-Za-z0-9._-]+\.(?:cloud\.databricks\.com|azuredatabricks\.net|gcp\.databricks\.com)",
        )
        .unwrap()
    });
    let bearer_re = BEARER_RE
        .get_or_init(|| Regex::new(r"(?i)Bearer\s+(?:\[REDACTED\]|[A-Za-z0-9._~+/=-]+)").unwrap());
    let dapi_re = DAPI_RE.get_or_init(|| Regex::new(r"\bdapi[a-fA-F0-9]{16,}\b").unwrap());
    let dose_re = DOSE_RE.get_or_init(|| Regex::new(r"\bdose[a-fA-F0-9]{16,}\b").unwrap());
    let aws_re =
        AWS_KEY_RE.get_or_init(|| Regex::new(r"\bA(?:SIA|KIA|IDA|ROA)[0-9A-Z]{16}\b").unwrap());
    let aws_sts_re = AWS_STS_RE.get_or_init(|| {
        Regex::new(r"\b(?:IQoJb3JpZ2luX2Vj|FwoGZXIvYXdz)[A-Za-z0-9+/=_-]{20,}\b").unwrap()
    });
    let gcs_re = GCS_RE.get_or_init(|| Regex::new(r"\bya29\.[A-Za-z0-9._-]+\b").unwrap());
    let jwt_re = JWT_RE.get_or_init(|| {
        Regex::new(r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b").unwrap()
    });
    let amz_goog_qp_re = AMZ_GOOG_QP_RE.get_or_init(|| {
        Regex::new(
            r#"(?i)\b(X-Amz-Signature|X-Amz-Credential|X-Amz-Security-Token|X-Goog-Signature|X-Goog-Credential|AWSAccessKeyId)=([^&\s"'<>\\`]+)"#,
        )
        .unwrap()
    });
    let sig_qp_re = SIG_QP_RE
        .get_or_init(|| Regex::new(r#"(?i)([?&](?:Signature|sig))=([^&\s"'<>\\`]+)"#).unwrap());
    let inline_kv_re = INLINE_KV_RE.get_or_init(|| {
        Regex::new(
            r#"(?i)(["']?(?:(?:s3|r2|aws)[._-]?(?:access[._-]?key[._-]?id|secret[._-]?access[._-]?key|session[._-]?token)|access_token|refresh_token|id_token|client_secret|bearer_token|sas_token|adls\.sas-token|gcs\.oauth2\.token)["']?\s*[:=]\s*["']?)([A-Za-z0-9+/=._~-]{8,})"#,
        )
        .unwrap()
    });

    let s = url_re.replace_all(input, SCRUBBED_ORIGIN);
    let s = host_re.replace_all(&s, SCRUBBED_HOST);
    let s = bearer_re.replace_all(&s, "Bearer [REDACTED]");
    let s = dapi_re.replace_all(&s, "[REDACTED]");
    let s = dose_re.replace_all(&s, "[REDACTED]");
    let s = aws_re.replace_all(&s, "[REDACTED]");
    let s = aws_sts_re.replace_all(&s, "[REDACTED]");
    let s = gcs_re.replace_all(&s, "[REDACTED]");
    let s = jwt_re.replace_all(&s, "[REDACTED]");
    let s = amz_goog_qp_re.replace_all(&s, "${1}=[REDACTED]");
    let s = sig_qp_re.replace_all(&s, "${1}=[REDACTED]");
    let s = inline_kv_re.replace_all(&s, "${1}[REDACTED]");
    scrub_emails(&s)
}

/// Returns `true` when a JSON key holds credentials or tokens that must be redacted.
pub fn is_sensitive_json_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "token_type" | "issued_token_type" | "next-page-token" | "pagetoken" | "page_token"
    ) {
        return false;
    }
    matches!(
        lower.as_str(),
        "token"
            | "access_token"
            | "refresh_token"
            | "id_token"
            | "client_secret"
            | "client-secret"
            | "authorization"
            | "password"
            | "bearer_token"
            | "bearertoken"
            | "s3.access-key-id"
            | "s3.secret-access-key"
            | "s3.session-token"
            | "r2.access-key-id"
            | "r2.secret-access-key"
            | "r2.session-token"
            | "aws_access_key_id"
            | "aws_secret_access_key"
            | "aws_session_token"
            | "accesskeyid"
            | "secretaccesskey"
            | "sessiontoken"
            | "sas_token"
            | "sastoken"
            | "adls.sas-token"
            | "gcs.oauth2.token"
            | "x-amz-security-token"
    ) || lower.ends_with(".sas-token")
        || lower.contains("sas-token.")
        || lower.ends_with(".oauth2.token")
        || lower.ends_with(".access-key-id")
        || lower.ends_with(".secret-access-key")
        || lower.ends_with(".session-token")
        || lower.contains("client_secret")
        || lower.contains("client-secret")
        || lower.contains("access_token")
        || lower.contains("bearer_token")
}

/// Recursively scrubs sensitive JSON fields and applies [`scrub_text`] to all string values.
pub fn scrub_json(value: &Value) -> Value {
    match value {
        Value::String(s) => Value::String(scrub_text(s)),
        Value::Array(arr) => Value::Array(arr.iter().map(scrub_json).collect()),
        Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                if is_sensitive_json_key(k) {
                    if let Value::String(s) = v {
                        if s.is_empty() {
                            out.insert(k.clone(), Value::String(String::new()));
                        } else {
                            out.insert(k.clone(), Value::String("[REDACTED]".to_string()));
                        }
                    } else {
                        out.insert(k.clone(), scrub_json(v));
                    }
                } else {
                    out.insert(k.clone(), scrub_json(v));
                }
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// Scrubs sensitive query parameter keys and applies [`scrub_text`] to all query values.
pub fn scrub_query(query: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    query
        .iter()
        .map(|(k, v)| {
            let lower = k.to_ascii_lowercase();
            let scrubbed_val = if matches!(
                lower.as_str(),
                "token"
                    | "access_token"
                    | "refresh_token"
                    | "id_token"
                    | "sig"
                    | "signature"
                    | "sas"
                    | "sas_token"
                    | "secret"
                    | "client_secret"
                    | "key"
                    | "credential"
                    | "password"
                    | "x-amz-signature"
                    | "x-amz-credential"
                    | "x-amz-security-token"
                    | "x-goog-signature"
                    | "x-goog-credential"
                    | "awsaccesskeyid"
            ) {
                "[REDACTED]".to_string()
            } else {
                scrub_text(v)
            };
            (k.clone(), scrubbed_val)
        })
        .collect()
}

/// Returns a scrubbed copy of a [`CheckOutcome`].
pub fn scrub_outcome(outcome: &CheckOutcome) -> CheckOutcome {
    let mut clean = outcome.clone();
    clean.error_model = outcome.error_model.as_ref().map(scrub_json);
    clean.stderr_excerpt = outcome.stderr_excerpt.as_deref().map(scrub_text);
    clean.notes = outcome.notes.as_deref().map(scrub_text);
    clean.evidence = outcome.evidence.as_ref().map(|ev| CheckEvidence {
        request: scrub_text(&ev.request),
        response_excerpt: ev.response_excerpt.as_deref().map(scrub_text),
        cassette_hint: ev.cassette_hint.as_deref().map(scrub_text),
    });
    clean
}

/// Returns a scrubbed copy of a [`ConformanceReport`].
pub fn scrub_report(report: &ConformanceReport) -> ConformanceReport {
    let mut clean = report.clone();
    clean.catalog_uri = scrub_text(&report.catalog_uri);
    clean.outcomes = report.outcomes.iter().map(scrub_outcome).collect();
    clean
}

/// Checks serialized cassette, JSON, Markdown, or HTML text for leaked secrets,
/// Databricks workspace hostnames, signed URL tokens, AWS/GCS/Databricks keys, or emails.
pub fn assert_no_secrets(content: &str) -> Result<(), Vec<String>> {
    static HOST_RE: OnceLock<Regex> = OnceLock::new();
    static DAPI_RE: OnceLock<Regex> = OnceLock::new();
    static DOSE_RE: OnceLock<Regex> = OnceLock::new();
    static AWS_KEY_RE: OnceLock<Regex> = OnceLock::new();
    static AWS_STS_RE: OnceLock<Regex> = OnceLock::new();
    static GCS_RE: OnceLock<Regex> = OnceLock::new();
    static JWT_RE: OnceLock<Regex> = OnceLock::new();
    static BEARER_RE: OnceLock<Regex> = OnceLock::new();
    static AMZ_GOOG_QP_RE: OnceLock<Regex> = OnceLock::new();
    static SIG_QP_RE: OnceLock<Regex> = OnceLock::new();
    static INLINE_KV_RE: OnceLock<Regex> = OnceLock::new();
    static EMAIL_RE: OnceLock<Regex> = OnceLock::new();

    let mut leaks = Vec::new();

    let simple_checks: [(&str, &Regex); 7] = [
        (
            "databricks hostname",
            HOST_RE.get_or_init(|| {
                Regex::new(
                    r"[A-Za-z0-9._-]+\.(?:cloud\.databricks\.com|azuredatabricks\.net|gcp\.databricks\.com)",
                )
                .unwrap()
            }),
        ),
        (
            "databricks dapi token",
            DAPI_RE.get_or_init(|| Regex::new(r"\bdapi[a-fA-F0-9]{16,}\b").unwrap()),
        ),
        (
            "databricks oauth sp secret",
            DOSE_RE.get_or_init(|| Regex::new(r"\bdose[a-fA-F0-9]{16,}\b").unwrap()),
        ),
        (
            "aws access key",
            AWS_KEY_RE
                .get_or_init(|| Regex::new(r"\bA(?:SIA|KIA|IDA|ROA)[0-9A-Z]{16}\b").unwrap()),
        ),
        (
            "aws sts session token",
            AWS_STS_RE.get_or_init(|| {
                Regex::new(r"\b(?:IQoJb3JpZ2luX2Vj|FwoGZXIvYXdz)[A-Za-z0-9+/=_-]{20,}\b").unwrap()
            }),
        ),
        (
            "gcs oauth token",
            GCS_RE.get_or_init(|| Regex::new(r"\bya29\.[A-Za-z0-9._-]+\b").unwrap()),
        ),
        (
            "jwt token",
            JWT_RE.get_or_init(|| {
                Regex::new(
                    r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b",
                )
                .unwrap()
            }),
        ),
    ];

    for (label, re) in simple_checks {
        if let Some(m) = re.find(content) {
            leaks.push(format!("{label}: matched `{}`", m.as_str()));
        }
    }

    let bearer_re = BEARER_RE
        .get_or_init(|| Regex::new(r"(?i)Bearer\s+(\[REDACTED\]|[A-Za-z0-9._~+/=-]+)").unwrap());
    for caps in bearer_re.captures_iter(content) {
        if let Some(tok) = caps.get(1) {
            if tok.as_str() != "[REDACTED]" {
                leaks.push(format!("unredacted bearer token: `{}`", tok.as_str()));
            }
        }
    }

    let amz_goog_qp_re = AMZ_GOOG_QP_RE.get_or_init(|| {
        Regex::new(
            r#"(?i)\b(X-Amz-Signature|X-Amz-Credential|X-Amz-Security-Token|X-Goog-Signature|X-Goog-Credential|AWSAccessKeyId)=([^&\s"'<>\\`]+)"#,
        )
        .unwrap()
    });
    for caps in amz_goog_qp_re.captures_iter(content) {
        if let (Some(k), Some(v)) = (caps.get(1), caps.get(2)) {
            if v.as_str() != "[REDACTED]" {
                leaks.push(format!(
                    "unredacted signed URL parameter `{}={}`",
                    k.as_str(),
                    v.as_str()
                ));
            }
        }
    }

    let sig_qp_re = SIG_QP_RE
        .get_or_init(|| Regex::new(r#"(?i)([?&](?:Signature|sig))=([^&\s"'<>\\`]+)"#).unwrap());
    for caps in sig_qp_re.captures_iter(content) {
        if let (Some(k), Some(v)) = (caps.get(1), caps.get(2)) {
            if v.as_str() != "[REDACTED]" {
                leaks.push(format!(
                    "unredacted signature query param `{}={}`",
                    k.as_str(),
                    v.as_str()
                ));
            }
        }
    }

    let inline_kv_re = INLINE_KV_RE.get_or_init(|| {
        Regex::new(
            r#"(?i)(["']?(?:(?:s3|r2|aws)[._-]?(?:access[._-]?key[._-]?id|secret[._-]?access[._-]?key|session[._-]?token)|access_token|refresh_token|id_token|client_secret|bearer_token|sas_token|adls\.sas-token|gcs\.oauth2\.token)["']?\s*[:=]\s*["']?)([A-Za-z0-9+/=._~-]{8,})"#,
        )
        .unwrap()
    });
    for caps in inline_kv_re.captures_iter(content) {
        if let (Some(k), Some(v)) = (caps.get(1), caps.get(2)) {
            if v.as_str() != "[REDACTED]" {
                leaks.push(format!(
                    "unredacted inline secret `{}{}`",
                    k.as_str(),
                    v.as_str()
                ));
            }
        }
    }

    let email_re = EMAIL_RE
        .get_or_init(|| Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b").unwrap());
    for m in email_re.find_iter(content) {
        if !is_object_store_authority(content, m.start(), m.as_str()) {
            leaks.push(format!("unredacted email address `{}`", m.as_str()));
        }
    }

    if let Ok(json_val) = serde_json::from_str::<Value>(content) {
        check_json_secrets(&json_val, "$", &mut leaks);
    }

    if leaks.is_empty() {
        Ok(())
    } else {
        Err(leaks)
    }
}

fn check_json_secrets(val: &Value, path: &str, leaks: &mut Vec<String>) {
    match val {
        Value::Array(arr) => {
            for (idx, item) in arr.iter().enumerate() {
                check_json_secrets(item, &format!("{path}[{idx}]"), leaks);
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                let child = format!("{path}.{k}");
                if is_sensitive_json_key(k) {
                    if let Some(s) = v.as_str() {
                        if s != "[REDACTED]" && !s.is_empty() {
                            leaks.push(format!("unredacted sensitive field `{child}`"));
                        }
                    }
                } else {
                    check_json_secrets(v, &child, leaks);
                }
            }
        }
        _ => {}
    }
}

/// Recursively audits a file or directory of generated/committed artifacts (`.json`, `.md`,
/// `.html`, `.txt`, `.toml`, `.log`) via [`assert_no_secrets`], returning the count of
/// files verified or all detected leaks.
pub fn verify_path_no_secrets(path: &Path) -> Result<usize, Vec<String>> {
    let mut files = Vec::new();
    collect_auditable_files(path, &mut files)
        .map_err(|e| vec![format!("{}: {e}", path.display())])?;
    files.sort();

    let mut leaks = Vec::new();
    for file in &files {
        let raw =
            std::fs::read_to_string(file).map_err(|e| vec![format!("{}: {e}", file.display())])?;
        if let Err(file_leaks) = assert_no_secrets(&raw) {
            for leak in file_leaks {
                leaks.push(format!("{}: {leak}", file.display()));
            }
        }
    }

    if leaks.is_empty() {
        Ok(files.len())
    } else {
        Err(leaks)
    }
}

fn collect_auditable_files(path: &Path, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    let meta = std::fs::metadata(path)?;
    if meta.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    if meta.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let p = entry.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(name, ".git" | "target" | ".venv") {
                continue;
            }
            if p.is_dir() {
                collect_auditable_files(&p, out)?;
            } else if p.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                matches!(
                    ext,
                    "json" | "md" | "html" | "txt" | "toml" | "log" | "xml" | "svg"
                )
            }) {
                out.push(p);
            }
        }
    }
    Ok(())
}

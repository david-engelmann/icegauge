//! Automatic scrubbing of auth headers, OAuth tokens, vended cloud credentials,
//! emails, signed URLs, and Databricks workspace hostnames.
//!
//! Core redaction and verification logic lives in [`icegauge_spec::scrub`] so cassettes,
//! JSON results, Markdown reports, HTML reports, and logs share one sanitizer.

use crate::cassette::CassetteEntry;
use crate::error::VcrError;
use std::path::Path;

pub use icegauge_spec::scrub::{
    assert_no_secrets, is_sensitive_json_key, scrub_header_value, scrub_headers, scrub_json,
    scrub_query, scrub_text, verify_path_no_secrets, SCRUBBED_HOST, SCRUBBED_ORIGIN,
};

/// Returns a scrubbed copy of a [`CassetteEntry`].
pub fn scrub_entry(entry: &CassetteEntry) -> CassetteEntry {
    let mut scrubbed = entry.clone();
    scrubbed.path = scrub_text(&entry.path);
    scrubbed.query = scrub_query(&entry.query);
    scrubbed.match_headers = scrub_headers(&entry.match_headers);
    scrubbed.request_headers = scrub_headers(&entry.request_headers);
    scrubbed.response_headers = scrub_headers(&entry.response_headers);
    scrubbed.request_body = entry.request_body.as_ref().map(scrub_json);
    scrubbed.response_body = scrub_json(&entry.response_body);
    scrubbed
}

/// Verifies every `*.json` cassette file in `dir` parses as a [`CassetteEntry`]
/// and passes [`assert_no_secrets`], returning the verified cassette count.
pub fn verify_cassette_dir(dir: &Path) -> Result<usize, VcrError> {
    let mut files: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|res| res.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();

    let mut leaks = Vec::new();
    for path in &files {
        let raw = std::fs::read_to_string(path)?;
        let _: CassetteEntry = serde_json::from_str(&raw)?;
        if let Err(file_leaks) = assert_no_secrets(&raw) {
            for leak in file_leaks {
                leaks.push(format!("{}: {leak}", path.display()));
            }
        }
    }

    if leaks.is_empty() {
        Ok(files.len())
    } else {
        Err(VcrError::SecretLeak(leaks))
    }
}

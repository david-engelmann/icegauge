//! Cassette storage, deterministic request matching, and secret-checked persistence.

use crate::error::VcrError;
use crate::scrub::{assert_no_secrets, scrub_entry};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Single recorded or seeded HTTP interaction for an Iceberg REST Catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CassetteEntry {
    #[serde(default)]
    pub id: String,
    pub method: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub query: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub match_headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub request_body_contains: Vec<String>,
    pub status: u16,
    #[serde(default)]
    pub request_headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_body: Option<Value>,
    #[serde(default)]
    pub response_headers: BTreeMap<String, String>,
    pub response_body: Value,
}

/// Incoming HTTP request attributes matched against a [`CassetteStore`].
#[derive(Debug, Clone)]
pub struct ReplayRequest<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a BTreeMap<String, String>,
    pub headers: &'a BTreeMap<String, String>,
    pub body_text: &'a str,
}

/// Deterministic in-memory store of scrubbed [`CassetteEntry`] interactions.
#[derive(Debug, Clone, Default)]
pub struct CassetteStore {
    entries: Vec<CassetteEntry>,
}

impl CassetteStore {
    /// Loads and sorts all `*.json` cassette files in `dir`.
    pub fn load_dir(dir: &Path) -> Result<Self, VcrError> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|res| res.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
            .collect();
        files.sort();

        let mut entries = Vec::with_capacity(files.len());
        for path in files {
            let raw = std::fs::read_to_string(&path)?;
            let mut entry: CassetteEntry = serde_json::from_str(&raw)?;
            if entry.id.is_empty() {
                entry.id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("cassette")
                    .to_string();
            }
            entries.push(entry);
        }

        Ok(Self { entries })
    }

    /// Creates a store directly from a vector of entries.
    pub fn from_entries(entries: Vec<CassetteEntry>) -> Self {
        Self { entries }
    }

    /// Number of loaded cassette entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if no cassette entries are loaded.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns a slice of all loaded entries.
    pub fn entries(&self) -> &[CassetteEntry] {
        &self.entries
    }

    /// Finds the highest-specificity matching cassette entry for an incoming request.
    pub fn find_match(&self, req: &ReplayRequest<'_>) -> Option<&CassetteEntry> {
        let req_path = normalize_rest_path(req.path);
        let mut best: Option<(usize, &CassetteEntry)> = None;

        for entry in &self.entries {
            if !entry.method.eq_ignore_ascii_case(req.method) {
                continue;
            }
            if normalize_rest_path(&entry.path) != req_path {
                continue;
            }

            let mut score: usize = 1;

            // Query match
            let mut query_ok = true;
            for (qk, qv) in &entry.query {
                match req.query.get(qk) {
                    Some(actual) if actual == qv => score += 10,
                    _ => {
                        query_ok = false;
                        break;
                    }
                }
            }
            if !query_ok {
                continue;
            }

            // Header match (case-insensitive)
            let mut headers_ok = true;
            for (hk, hv) in &entry.match_headers {
                let hk_lower = hk.to_ascii_lowercase();
                let found = req
                    .headers
                    .iter()
                    .find(|(k, _)| k.to_ascii_lowercase() == hk_lower)
                    .map(|(_, v)| v.to_ascii_lowercase().contains(&hv.to_ascii_lowercase()))
                    .unwrap_or(false);
                if found {
                    score += 20;
                } else {
                    headers_ok = false;
                    break;
                }
            }
            if !headers_ok {
                continue;
            }

            // Request body substring match
            let mut body_ok = true;
            for needle in &entry.request_body_contains {
                if req.body_text.contains(needle) {
                    score += 30;
                } else {
                    body_ok = false;
                    break;
                }
            }
            if !body_ok {
                continue;
            }

            match best {
                None => best = Some((score, entry)),
                Some((best_score, _)) if score > best_score => best = Some((score, entry)),
                _ => {}
            }
        }

        best.map(|(_, e)| e)
    }
}

/// Normalizes catalog base prefixes (`/api/2.1/unity-catalog/iceberg-rest/v1/...`, `/api/catalog/v1/...`)
/// to `/v1/...` so cassettes recorded against different catalog mount paths replay cleanly.
pub fn normalize_rest_path(path: &str) -> String {
    let trimmed = path.split('?').next().unwrap_or(path);
    if let Some(idx) = trimmed.find("/v1/") {
        trimmed[idx..].to_string()
    } else if trimmed.ends_with("/v1") {
        "/v1".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Scrubs `entry`, verifies zero secret leakage, and persists it as pretty-printed JSON.
pub fn write_cassette_entry(
    dir: &Path,
    seq: usize,
    entry: &CassetteEntry,
) -> Result<PathBuf, VcrError> {
    std::fs::create_dir_all(dir)?;
    let scrubbed = scrub_entry(entry);
    let serialized = serde_json::to_string_pretty(&scrubbed)?;
    assert_no_secrets(&serialized).map_err(VcrError::SecretLeak)?;

    let sanitized_path = scrubbed
        .path
        .trim_start_matches('/')
        .replace(['/', '{', '}', ':'], "_");
    let slug = if sanitized_path.is_empty() {
        "root".to_string()
    } else {
        sanitized_path.chars().take(48).collect()
    };
    let filename = format!(
        "{seq:03}_{}_{}.json",
        scrubbed.method.to_ascii_lowercase(),
        slug
    );
    let out_path = dir.join(filename);
    std::fs::write(&out_path, serialized)?;
    Ok(out_path)
}

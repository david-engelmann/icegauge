//! Structured conformance check registry across the 5 Iceberg REST suites.

use crate::profile::CatalogProfile;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The 5 conformance suites defined by `icegauge`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CheckSuite {
    Discovery,
    V2Core,
    V3UnityCatalog,
    ViewsAndCredentials,
    ConcurrencyAndAbac,
}

impl CheckSuite {
    /// Human-readable suite name for reports and compatibility matrices.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Discovery => "1. Discovery & OAuth/REST Config",
            Self::V2Core => "2. Iceberg v2 Core",
            Self::V3UnityCatalog => "3. Iceberg v3 & UC Managed Iceberg",
            Self::ViewsAndCredentials => "4. External UC Views & Credential Vending",
            Self::ConcurrencyAndAbac => "5. Optimistic Concurrency & ABAC",
        }
    }

    /// Short kebab-case identifier for filtering and machine-readable logs.
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Discovery => "discovery",
            Self::V2Core => "v2-core",
            Self::V3UnityCatalog => "v3-uc",
            Self::ViewsAndCredentials => "views-credentials",
            Self::ConcurrencyAndAbac => "concurrency-abac",
        }
    }

    /// All suites in canonical execution order.
    pub fn all() -> &'static [CheckSuite] {
        &[
            Self::Discovery,
            Self::V2Core,
            Self::V3UnityCatalog,
            Self::ViewsAndCredentials,
            Self::ConcurrencyAndAbac,
        ]
    }
}

impl fmt::Display for CheckSuite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

impl std::str::FromStr for CheckSuite {
    type Err = crate::error::SpecError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "discovery" => Ok(Self::Discovery),
            "v2-core" | "v2" => Ok(Self::V2Core),
            "v3-uc" | "v3" => Ok(Self::V3UnityCatalog),
            "views-credentials" | "views" | "credentials" => Ok(Self::ViewsAndCredentials),
            "concurrency-abac" | "concurrency" | "abac" => Ok(Self::ConcurrencyAndAbac),
            other => Err(crate::error::SpecError::InvalidEngine(format!(
                "unknown suite `{other}` (expected: discovery, v2-core, v3-uc, views-credentials, concurrency-abac)"
            ))),
        }
    }
}

/// Static specification of a single conformance check.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: &'static str,
    pub suite: CheckSuite,
    pub title: &'static str,
    pub description: &'static str,
    pub spec_ref: &'static str,
    pub requires_v3: bool,
    pub requires_views: bool,
    pub requires_vended_credentials: bool,
    pub requires_abac: bool,
    pub mutating: bool,
}

/// Returns the full conformance registry across all 5 suites (17 checks).
pub fn all_checks() -> Vec<CheckSpec> {
    vec![
        // 1. Discovery & OAuth/REST Config
        CheckSpec {
            id: "disc.config",
            suite: CheckSuite::Discovery,
            title: "REST /v1/config discovery",
            description: "Fetch catalog config overrides, defaults, and advertised endpoints",
            spec_ref: "Iceberg REST OpenAPI GET /v1/config",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "disc.oauth_token",
            suite: CheckSuite::Discovery,
            title: "OAuth2 token exchange",
            description: "Validate /v1/oauth/tokens client-credentials / token-exchange response",
            spec_ref: "Iceberg REST OpenAPI POST /v1/oauth/tokens",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "disc.list_namespaces",
            suite: CheckSuite::Discovery,
            title: "List & load namespaces",
            description: "Enumerate catalog namespaces and load target namespace properties",
            spec_ref: "Iceberg REST OpenAPI GET /v1/{prefix}/namespaces",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        // 2. Iceberg v2 Core
        CheckSpec {
            id: "v2.create_table",
            suite: CheckSuite::V2Core,
            title: "Create Iceberg v2 table",
            description: "Create a format-version 2 table via REST catalog and validate metadata",
            spec_ref: "Iceberg REST OpenAPI POST /v1/{prefix}/namespaces/{ns}/tables",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: true,
        },
        CheckSpec {
            id: "v2.load_table",
            suite: CheckSuite::V2Core,
            title: "Load v2 table & list tables",
            description: "List namespace tables and deserialize v2 LoadTableResult schema & refs",
            spec_ref: "Iceberg REST OpenAPI GET /v1/{prefix}/namespaces/{ns}/tables/{table}",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "v2.schema_evolution",
            suite: CheckSuite::V2Core,
            title: "v2 schema evolution commit",
            description: "Commit add-schema + set-current-schema updates on a v2 table",
            spec_ref: "Iceberg REST OpenAPI POST /v1/{prefix}/namespaces/{ns}/tables/{table}",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: true,
        },
        CheckSpec {
            id: "v2.snapshot_history",
            suite: CheckSuite::V2Core,
            title: "v2 snapshot & manifest history",
            description: "Inspect v2 snapshot lineage, current-snapshot-id, and snapshot log",
            spec_ref: "Iceberg Table Spec v2 Snapshots",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        // 3. Iceberg v3 & UC Managed Iceberg
        CheckSpec {
            id: "v3.metadata_parse",
            suite: CheckSuite::V3UnityCatalog,
            title: "Format v3 metadata load",
            description: "Deserialize format-version 3 table metadata and UC managed properties",
            spec_ref: "Iceberg Table Spec v3 Metadata",
            requires_v3: true,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "v3.deletion_vectors",
            suite: CheckSuite::V3UnityCatalog,
            title: "v3 deletion vectors capability",
            description: "Verify engine support for format-v3 puffin deletion vectors and properties",
            spec_ref: "Iceberg Table Spec v3 Deletion Vectors",
            requires_v3: true,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "v3.row_lineage",
            suite: CheckSuite::V3UnityCatalog,
            title: "v3 row lineage tracking",
            description: "Validate next-row-id, snapshot first-row-id, and added-rows metadata",
            spec_ref: "Iceberg Table Spec v3 Row Lineage",
            requires_v3: true,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "v3.variant_type",
            suite: CheckSuite::V3UnityCatalog,
            title: "v3 VARIANT column support",
            description: "Resolve semi-structured VARIANT column in Iceberg schema and Arrow/SQL mapping",
            spec_ref: "Iceberg Table Spec v3 Variant Type",
            requires_v3: true,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "v3.partition_to_liquid_clustering",
            suite: CheckSuite::V3UnityCatalog,
            title: "Partition-to-liquid-clustering translation",
            description: "Create partitioned v3 table and verify UC CLUSTER BY liquid clustering reload",
            spec_ref: "Databricks UC Managed Iceberg v3 Liquid Clustering",
            requires_v3: true,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: true,
        },
        // 4. External UC Views & Credential Vending
        CheckSpec {
            id: "views.list_and_load",
            suite: CheckSuite::ViewsAndCredentials,
            title: "External UC views list & load",
            description: "Probe /v1/{prefix}/namespaces/{ns}/views list and view metadata load",
            spec_ref: "Iceberg REST View API",
            requires_v3: false,
            requires_views: true,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "views.dialect_resolution",
            suite: CheckSuite::ViewsAndCredentials,
            title: "UC view SQL dialect resolution",
            description: "Verify engine SQL parser/planner resolution against UC Spark-SQL view dialect",
            spec_ref: "Databricks External UC Views Dialect Semantics",
            requires_v3: false,
            requires_views: true,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: false,
        },
        CheckSpec {
            id: "cred.vended_credentials",
            suite: CheckSuite::ViewsAndCredentials,
            title: "Vended credentials delegation",
            description: "Request X-Iceberg-Access-Delegation: vended-credentials and inspect storage-credentials",
            spec_ref: "Iceberg REST Credential Vending",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: true,
            requires_abac: false,
            mutating: false,
        },
        // 5. Optimistic Concurrency & ABAC
        CheckSpec {
            id: "conc.optimistic_conflict",
            suite: CheckSuite::ConcurrencyAndAbac,
            title: "Optimistic commit conflict (409)",
            description: "Submit stale assert-ref-snapshot-id requirement and capture 409 CommitFailedException",
            spec_ref: "Iceberg REST Optimistic Concurrency",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: false,
            mutating: true,
        },
        CheckSpec {
            id: "abac.row_filter_column_mask",
            suite: CheckSuite::ConcurrencyAndAbac,
            title: "ABAC row-filter / column-mask probe",
            description: "Load ABAC-governed table and record exact 403 ForbiddenException ErrorModel",
            spec_ref: "Databricks Unity Catalog ABAC Governance",
            requires_v3: false,
            requires_views: false,
            requires_vended_credentials: false,
            requires_abac: true,
            mutating: false,
        },
    ]
}

/// Filters [`all_checks`] according to the feature flags in [`CatalogProfile`].
pub fn checks_for_profile(profile: &CatalogProfile) -> Vec<CheckSpec> {
    all_checks()
        .into_iter()
        .filter(|c| {
            (!c.requires_v3 || profile.enable_v3_checks)
                && (!c.requires_views || profile.enable_view_checks)
                && (!c.requires_vended_credentials || profile.vended_credentials)
                && (!c.requires_abac || profile.enable_abac_checks)
        })
        .collect()
}

/// Looks up a check specification by its identifier.
pub fn find_check(id: &str) -> Option<CheckSpec> {
    all_checks().into_iter().find(|c| c.id == id)
}

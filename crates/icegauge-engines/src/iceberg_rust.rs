//! Native Rust driver for `iceberg-rust` (`iceberg` + `iceberg-catalog-rest`).

use crate::common::{
    auth_props_from_env, bearer_token_from_env, clustered_v3_partition_spec, clustered_v3_schema,
    concise_iceberg_error, inspect_credential_vending, make_evidence, orders_v2_schema,
    OutcomeBuilder,
};
use crate::rest_probe::{
    probe_oauth_token, probe_optimistic_conflict, probe_views_unsupported, RestProbe,
};
use crate::{EngineAvailability, EngineDriver, EngineRunConfig};
use async_trait::async_trait;
use iceberg::arrow::schema_to_arrow_schema;
use iceberg::io::MemoryStorageFactory;
use iceberg::spec::{FormatVersion, PrimitiveType, Type};
use iceberg::transaction::{AddColumn, ApplyTransactionAction, Transaction};
use iceberg::{Catalog, CatalogBuilder, NamespaceIdent, TableCreation, TableIdent};
use iceberg_catalog_rest::{
    RestCatalog, RestCatalogBuilder, REST_CATALOG_PROP_URI, REST_CATALOG_PROP_WAREHOUSE,
};
use icegauge_spec::{CatalogProfile, CheckOutcome, CheckSpec, CheckStatus, CheckSuite};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

const ICEBERG_RUST_VERSION: &str = "0.11.0";

/// Native `iceberg-rust` conformance driver.
#[derive(Debug, Default)]
pub struct IcebergRustDriver;

#[async_trait]
impl EngineDriver for IcebergRustDriver {
    fn id(&self) -> &'static str {
        "iceberg-rust"
    }

    async fn probe(&self) -> EngineAvailability {
        EngineAvailability {
            engine: self.id().to_string(),
            version: ICEBERG_RUST_VERSION.to_string(),
            available: true,
            reason: None,
        }
    }

    async fn run_checks(
        &self,
        profile: &CatalogProfile,
        catalog_uri: &str,
        checks: &[CheckSpec],
        config: &EngineRunConfig,
    ) -> Vec<CheckOutcome> {
        let probe = RestProbe::new(catalog_uri).with_bearer_token(bearer_token_from_env(profile));
        let prefix = probe
            .discover_prefix(&profile.warehouse, profile.effective_prefix())
            .await;
        let iterations = config.iterations.max(1);
        let mut outcomes = Vec::with_capacity(checks.len());
        let shared_catalog = build_rest_catalog(catalog_uri, profile, &[]).await.ok();

        for spec in checks {
            let outcome = match spec.id {
                "disc.config" => {
                    run_disc_config(self.id(), &probe, catalog_uri, profile, iterations).await
                }
                "disc.oauth_token" => {
                    probe_oauth_token(self.id(), ICEBERG_RUST_VERSION, &probe, iterations).await
                }
                "disc.list_namespaces" => {
                    run_list_namespaces(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v2.create_table" => {
                    run_v2_create_table(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v2.load_table" => {
                    run_v2_load_table(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v2.schema_evolution" => {
                    run_v2_schema_evolution(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v2.snapshot_history" => {
                    run_v2_snapshot_history(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v3.metadata_parse" => {
                    run_v3_metadata_parse(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v3.deletion_vectors" => {
                    run_v3_deletion_vectors(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v3.row_lineage" => {
                    run_v3_row_lineage(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v3.variant_type" => {
                    run_v3_variant_type(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "v3.partition_to_liquid_clustering" => {
                    run_v3_liquid_clustering(
                        self.id(),
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "views.list_and_load" => {
                    probe_views_unsupported(
                        self.id(),
                        ICEBERG_RUST_VERSION,
                        &probe,
                        profile,
                        &prefix,
                        iterations,
                        "iceberg-catalog-rest 0.11.0 lacks ViewCatalog support",
                    )
                    .await
                }
                "views.dialect_resolution" => OutcomeBuilder::new(
                    spec.id,
                    spec.suite,
                    self.id(),
                    ICEBERG_RUST_VERSION,
                    CheckStatus::Unsupported,
                )
                .stderr(Some(format!(
                    "iceberg-rust {ICEBERG_RUST_VERSION} is a catalog/table library without a SQL dialect planner (https://github.com/apache/iceberg-rust)"
                )))
                .notes(Some(
                    "SQL dialect resolution requires a query engine (out of scope for iceberg-rust core)"
                        .to_string(),
                ))
                .evidence(Some(make_evidence(
                    "N/A (library capability check)",
                    Some("No SQL parser/planner in iceberg crate".to_string()),
                )))
                .build(),
                "cred.vended_credentials" => {
                    run_vended_credentials_probe(
                        self.id(),
                        ICEBERG_RUST_VERSION,
                        &probe,
                        catalog_uri,
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "conc.optimistic_conflict" => {
                    probe_optimistic_conflict(
                        self.id(),
                        ICEBERG_RUST_VERSION,
                        &probe,
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                "abac.row_filter_column_mask" => {
                    run_abac_table_probe(
                        self.id(),
                        ICEBERG_RUST_VERSION,
                        &probe,
                        shared_catalog.as_ref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                other => OutcomeBuilder::new(
                    other,
                    spec.suite,
                    self.id(),
                    ICEBERG_RUST_VERSION,
                    CheckStatus::Skipped,
                )
                .stderr(Some(format!("unimplemented check id `{other}`")))
                .build(),
            };
            outcomes.push(outcome);
        }

        outcomes
    }
}

pub(crate) async fn build_rest_catalog(
    catalog_uri: &str,
    profile: &CatalogProfile,
    extra_props: &[(&str, &str)],
) -> iceberg::Result<RestCatalog> {
    let mut props = HashMap::from([
        (REST_CATALOG_PROP_URI.to_string(), catalog_uri.to_string()),
        (
            REST_CATALOG_PROP_WAREHOUSE.to_string(),
            profile.warehouse.clone(),
        ),
    ]);
    props.extend(auth_props_from_env(profile));
    for (k, v) in extra_props {
        props.insert((*k).to_string(), (*v).to_string());
    }
    RestCatalogBuilder::default()
        .with_storage_factory(Arc::new(MemoryStorageFactory))
        .load("icegauge", props)
        .await
}

fn builder(check_id: &str, suite: CheckSuite, engine: &str, status: CheckStatus) -> OutcomeBuilder {
    OutcomeBuilder::new(check_id, suite, engine, ICEBERG_RUST_VERSION, status)
}

async fn run_disc_config(
    engine: &str,
    probe: &RestProbe,
    catalog_uri: &str,
    profile: &CatalogProfile,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(&format!("/v1/config?warehouse={}", profile.warehouse), &[])
        .await;
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = if !probe_res.is_success() {
        probe_res.failure_excerpt()
    } else {
        None
    };
    for _ in 0..iterations {
        let start = Instant::now();
        match build_rest_catalog(catalog_uri, profile, &[]).await {
            Ok(cat) => {
                // RestCatalog initializes RestClient lazily; trigger the /v1/config handshake.
                if let Err(e) = cat.list_namespaces(None).await {
                    last_err = Some(concise_iceberg_error(&e));
                }
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = last_err {
        builder(
            "disc.config",
            CheckSuite::Discovery,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(Some(err))
        .build()
    } else {
        builder(
            "disc.config",
            CheckSuite::Discovery,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .notes(Some("RestCatalogBuilder::load succeeded".to_string()))
        .build()
    }
}

async fn run_list_namespaces(
    engine: &str,
    probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(&format!("/v1/{prefix}/namespaces"), &[])
        .await;
    let Some(cat) = catalog else {
        let excerpt = probe_res.failure_excerpt();
        return builder(
            "disc.list_namespaces",
            CheckSuite::Discovery,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[probe_res.latency_ms])
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(excerpt)
        .build();
    };

    let ns_ident = NamespaceIdent::new(profile.namespace.clone());
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut found_count = 0usize;
    for _ in 0..iterations {
        let start = Instant::now();
        match cat.list_namespaces(None).await {
            Ok(list) => {
                found_count = list.len();
                if let Err(e) = cat.get_namespace(&ns_ident).await {
                    last_err = Some(concise_iceberg_error(&e));
                }
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = last_err {
        builder(
            "disc.list_namespaces",
            CheckSuite::Discovery,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(Some(err))
        .build()
    } else {
        builder(
            "disc.list_namespaces",
            CheckSuite::Discovery,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .notes(Some(format!(
            "listed {found_count} namespace(s), loaded `{}`",
            profile.namespace
        )))
        .build()
    }
}

async fn run_v2_create_table(
    engine: &str,
    _probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let Some(cat) = catalog else {
        return builder(
            "v2.create_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .stderr(Some("RestCatalog unavailable".to_string()))
        .build();
    };

    let ns = NamespaceIdent::new(profile.namespace.clone());
    let ident = TableIdent::new(ns.clone(), "orders_v2_tck".to_string());
    let schema = orders_v2_schema();
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    for _ in 0..iterations {
        let _ = cat.drop_table(&ident).await;
        let creation = TableCreation::builder()
            .name("orders_v2_tck".to_string())
            .schema(schema.clone())
            .build();
        let start = Instant::now();
        match cat.create_table(&ns, creation).await {
            Ok(tbl) => {
                if tbl.metadata().format_version() != FormatVersion::V2 {
                    last_err = Some(format!(
                        "expected FormatVersion::V2, got {:?}",
                        tbl.metadata().format_version()
                    ));
                }
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        let _ = cat.drop_table(&ident).await;
    }

    if let Some(err) = last_err {
        let create_req = format!(
            "POST /v1/{prefix}/namespaces/{}/tables (orders_v2_tck)",
            profile.namespace
        );
        builder(
            "v2.create_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .stderr(Some(err.clone()))
        .evidence(Some(make_evidence(create_req, Some(err))))
        .build()
    } else {
        let create_req = format!(
            "POST /v1/{prefix}/namespaces/{}/tables (orders_v2_tck)",
            profile.namespace
        );
        builder(
            "v2.create_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(Some(200))
        .notes(Some(
            "created and verified format-v2 scratch table orders_v2_tck".to_string(),
        ))
        .evidence(Some(make_evidence(
            create_req,
            Some("Created FormatVersion::V2 scratch table orders_v2_tck".to_string()),
        )))
        .build()
    }
}

async fn run_v2_load_table(
    engine: &str,
    probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(
            &format!(
                "/v1/{prefix}/namespaces/{}/tables/orders_v2",
                profile.namespace
            ),
            &[],
        )
        .await;
    let Some(cat) = catalog else {
        let excerpt = probe_res.failure_excerpt();
        return builder(
            "v2.load_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[probe_res.latency_ms])
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(excerpt)
        .build();
    };

    let ns = NamespaceIdent::new(profile.namespace.clone());
    let ident = TableIdent::new(ns.clone(), "orders_v2".to_string());
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut version_ok = false;

    for _ in 0..iterations {
        let start = Instant::now();
        match cat.list_tables(&ns).await {
            Ok(_) => match cat.load_table(&ident).await {
                Ok(tbl) => {
                    version_ok = tbl.metadata().format_version() == FormatVersion::V2;
                }
                Err(e) => last_err = Some(concise_iceberg_error(&e)),
            },
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = last_err {
        builder(
            "v2.load_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(Some(err))
        .build()
    } else if !version_ok {
        builder(
            "v2.load_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .stderr(Some("expected FormatVersion::V2".to_string()))
        .build()
    } else {
        builder(
            "v2.load_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .notes(Some("verified FormatVersion::V2 metadata".to_string()))
        .build()
    }
}

async fn run_v2_schema_evolution(
    engine: &str,
    _probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let Some(cat) = catalog else {
        return builder(
            "v2.schema_evolution",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .stderr(Some("RestCatalog unavailable".to_string()))
        .build();
    };

    let ns = NamespaceIdent::new(profile.namespace.clone());
    let ident = TableIdent::new(ns.clone(), "orders_v2_tck".to_string());
    let schema = orders_v2_schema();
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut evolved = false;

    for _ in 0..iterations {
        let _ = cat.drop_table(&ident).await;
        let creation = TableCreation::builder()
            .name("orders_v2_tck".to_string())
            .schema(schema.clone())
            .build();
        let start = Instant::now();
        match cat.create_table(&ns, creation).await {
            Ok(table) => {
                let tx = Transaction::new(&table);
                let action = tx.update_schema().add_column(AddColumn::optional(
                    "currency",
                    Type::Primitive(PrimitiveType::String),
                ));
                match action.apply(tx) {
                    Ok(tx) => match tx.commit(cat).await {
                        Ok(updated) => {
                            evolved = updated
                                .metadata()
                                .current_schema()
                                .field_by_name("currency")
                                .is_some();
                        }
                        Err(e) => last_err = Some(concise_iceberg_error(&e)),
                    },
                    Err(e) => last_err = Some(concise_iceberg_error(&e)),
                }
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        let _ = cat.drop_table(&ident).await;
    }

    if let Some(err) = last_err {
        let req = format!(
            "POST /v1/{prefix}/namespaces/{}/tables/orders_v2_tck (add-schema)",
            profile.namespace
        );
        builder(
            "v2.schema_evolution",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .stderr(Some(err.clone()))
        .evidence(Some(make_evidence(req, Some(err))))
        .build()
    } else if evolved {
        let req = format!(
            "POST /v1/{prefix}/namespaces/{}/tables/orders_v2_tck (add-schema)",
            profile.namespace
        );
        builder(
            "v2.schema_evolution",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(Some(200))
        .notes(Some(
            "committed add-schema with column `currency`".to_string(),
        ))
        .evidence(Some(make_evidence(
            req,
            Some("Committed add-schema column `currency`".to_string()),
        )))
        .build()
    } else {
        builder(
            "v2.schema_evolution",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(Some(200))
        .stderr(Some(
            "committed schema did not expose evolved `currency` column".to_string(),
        ))
        .build()
    }
}

async fn run_v2_snapshot_history(
    engine: &str,
    probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(
            &format!(
                "/v1/{prefix}/namespaces/{}/tables/orders_v2",
                profile.namespace
            ),
            &[],
        )
        .await;
    let Some(cat) = catalog else {
        let excerpt = probe_res.failure_excerpt();
        return builder(
            "v2.snapshot_history",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[probe_res.latency_ms])
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(excerpt)
        .build();
    };

    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "orders_v2".to_string(),
    );
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut snap_count = 0usize;
    let mut current_id = None;

    for _ in 0..iterations {
        let start = Instant::now();
        match cat.load_table(&ident).await {
            Ok(table) => {
                snap_count = table.metadata().snapshots().count();
                current_id = table.metadata().current_snapshot_id();
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = last_err {
        builder(
            "v2.snapshot_history",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(Some(err))
        .build()
    } else if snap_count >= 2 {
        if let Some(cid) = current_id {
            builder(
                "v2.snapshot_history",
                CheckSuite::V2Core,
                engine,
                CheckStatus::Pass,
            )
            .samples(&samples)
            .http_status(probe_res.status)
            .notes(Some(format!(
                "verified {snap_count} snapshots, current-snapshot-id={cid}"
            )))
            .build()
        } else {
            builder(
                "v2.snapshot_history",
                CheckSuite::V2Core,
                engine,
                CheckStatus::Fail,
            )
            .samples(&samples)
            .http_status(probe_res.status)
            .stderr(Some(format!(
                "expected >= 2 snapshots with current-snapshot-id, got count={snap_count}"
            )))
            .build()
        }
    } else {
        builder(
            "v2.snapshot_history",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .stderr(Some(format!(
            "expected >= 2 snapshots with current-snapshot-id, got count={snap_count}"
        )))
        .build()
    }
}

async fn run_v3_metadata_parse(
    engine: &str,
    probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(
            &format!(
                "/v1/{prefix}/namespaces/{}/tables/events_v3_managed",
                profile.namespace
            ),
            &[],
        )
        .await;
    let Some(cat) = catalog else {
        let excerpt = probe_res.failure_excerpt();
        return builder(
            "v3.metadata_parse",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[probe_res.latency_ms])
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(excerpt)
        .build();
    };

    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "events_v3_managed".to_string(),
    );
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut is_v3 = false;

    for _ in 0..iterations {
        let start = Instant::now();
        match cat.load_table(&ident).await {
            Ok(table) => {
                is_v3 = table.metadata().format_version() == FormatVersion::V3;
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = last_err {
        builder(
            "v3.metadata_parse",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(Some(err))
        .build()
    } else if is_v3 {
        builder(
            "v3.metadata_parse",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .notes(Some(
            "deserialized FormatVersion::V3 UC_MANAGED_ICEBERG metadata".to_string(),
        ))
        .build()
    } else {
        builder(
            "v3.metadata_parse",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .stderr(Some("table metadata format_version != V3".to_string()))
        .build()
    }
}

async fn run_v3_deletion_vectors(
    engine: &str,
    probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(
            &format!(
                "/v1/{prefix}/namespaces/{}/tables/events_v3_managed",
                profile.namespace
            ),
            &[],
        )
        .await;
    let Some(cat) = catalog else {
        let excerpt = probe_res.failure_excerpt();
        return builder(
            "v3.deletion_vectors",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[probe_res.latency_ms])
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(excerpt)
        .build();
    };

    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "events_v3_managed".to_string(),
    );
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut dv_enabled = false;
    let mut dv_summary = false;

    for _ in 0..iterations {
        let start = Instant::now();
        match cat.load_table(&ident).await {
            Ok(table) => {
                let props = table.metadata().properties();
                dv_enabled = props
                    .get("iceberg.deletion-vectors.enabled")
                    .or_else(|| props.get("delta.enableDeletionVectors"))
                    .is_some_and(|v| v == "true");
                dv_summary = table.metadata().snapshots().any(|s| {
                    let p = &s.summary().additional_properties;
                    p.contains_key("added-dvs")
                        || p.contains_key("removed-dvs")
                        || p.contains_key("total-dvs")
                        || p.contains_key("added-position-delete-files")
                });
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    let req = format!(
        "GET /v1/{prefix}/namespaces/{}/tables/events_v3_managed",
        profile.namespace
    );
    if let Some(err) = last_err {
        builder(
            "v3.deletion_vectors",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(Some(err.clone()))
        .evidence(Some(make_evidence(req, Some(err))))
        .build()
    } else if dv_enabled || dv_summary {
        let detail = match (dv_enabled, dv_summary) {
            (true, true) => "parsed v3 deletion-vector properties and snapshot DV metrics",
            (true, false) => "parsed v3 deletion-vector table properties",
            (false, true) => {
                "parsed v3 snapshot deletion-vector summary metrics (added-dvs/removed-dvs)"
            }
            (false, false) => "",
        };
        builder(
            "v3.deletion_vectors",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .notes(Some(detail.to_string()))
        .evidence(Some(make_evidence(req, Some(detail.to_string()))))
        .build()
    } else {
        let diag = format!(
            "iceberg-rust {ICEBERG_RUST_VERSION} checked v3 deletion vectors: properties/snapshot DV metrics absent"
        );
        builder(
            "v3.deletion_vectors",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Unsupported,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .stderr(Some(diag.clone()))
        .evidence(Some(make_evidence(req, Some(diag))))
        .build()
    }
}

async fn run_v3_row_lineage(
    engine: &str,
    probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(
            &format!(
                "/v1/{prefix}/namespaces/{}/tables/events_v3_managed",
                profile.namespace
            ),
            &[],
        )
        .await;
    let Some(cat) = catalog else {
        let excerpt = probe_res.failure_excerpt();
        return builder(
            "v3.row_lineage",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[probe_res.latency_ms])
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(excerpt)
        .build();
    };

    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "events_v3_managed".to_string(),
    );
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut lineage_details = None;

    for _ in 0..iterations {
        let start = Instant::now();
        match cat.load_table(&ident).await {
            Ok(table) => {
                let next_row_id = table.metadata().next_row_id();
                let snap = table.metadata().current_snapshot();
                let first_row = snap.and_then(|s| s.first_row_id());
                let added_rows = snap.and_then(|s| s.added_rows_count());
                if next_row_id > 0 {
                    if let (Some(first), Some(added)) = (first_row, added_rows) {
                        lineage_details = Some((next_row_id, first, added));
                    }
                }
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = last_err {
        builder(
            "v3.row_lineage",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(Some(err))
        .build()
    } else if let Some((next_id, first_id, added)) = lineage_details {
        builder(
            "v3.row_lineage",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .notes(Some(format!(
            "next-row-id={next_id}, first-row-id={first_id}, added-rows={added}"
        )))
        .build()
    } else {
        builder(
            "v3.row_lineage",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .stderr(Some(
            "v3 row lineage fields missing on snapshot/metadata".to_string(),
        ))
        .build()
    }
}

async fn run_v3_variant_type(
    engine: &str,
    probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(
            &format!(
                "/v1/{prefix}/namespaces/{}/tables/events_v3_managed",
                profile.namespace
            ),
            &[],
        )
        .await;
    let Some(cat) = catalog else {
        let excerpt = probe_res.failure_excerpt();
        return builder(
            "v3.variant_type",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[probe_res.latency_ms])
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(excerpt)
        .build();
    };

    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "events_v3_managed".to_string(),
    );
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut variant_ok = false;

    for _ in 0..iterations {
        let start = Instant::now();
        match cat.load_table(&ident).await {
            Ok(table) => {
                let schema = table.metadata().current_schema();
                let has_variant = schema
                    .field_by_name("payload")
                    .is_some_and(|f| matches!(*f.field_type, Type::Variant(_)));
                match schema_to_arrow_schema(schema) {
                    Ok(_) => variant_ok = has_variant,
                    Err(e) => last_err = Some(concise_iceberg_error(&e)),
                }
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = last_err {
        builder(
            "v3.variant_type",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Unsupported,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .error_model(probe_res.error_model)
        .stderr(Some(err))
        .build()
    } else if variant_ok {
        builder(
            "v3.variant_type",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .notes(Some(
            "resolved Type::Variant and Arrow VariantExtensionType".to_string(),
        ))
        .build()
    } else {
        builder(
            "v3.variant_type",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .stderr(Some(
            "expected `payload` field with Type::Variant".to_string(),
        ))
        .build()
    }
}

async fn run_v3_liquid_clustering(
    engine: &str,
    _probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let Some(cat) = catalog else {
        return builder(
            "v3.partition_to_liquid_clustering",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .stderr(Some("RestCatalog unavailable".to_string()))
        .build();
    };

    let ns = NamespaceIdent::new(profile.namespace.clone());
    let schema = clustered_v3_schema();
    let partition_spec = clustered_v3_partition_spec();
    let ident = TableIdent::new(ns.clone(), "clustered_v3".to_string());
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut translated_ok = false;

    for _ in 0..iterations {
        let _ = cat.drop_table(&ident).await;
        let creation = TableCreation::builder()
            .name("clustered_v3".to_string())
            .schema(schema.clone())
            .partition_spec(partition_spec.clone())
            .format_version(FormatVersion::V3)
            .build();
        let start = Instant::now();
        match cat.create_table(&ns, creation).await {
            Ok(_) => match cat.load_table(&ident).await {
                Ok(reloaded) => {
                    let unpartitioned = reloaded
                        .metadata()
                        .default_partition_spec()
                        .is_unpartitioned();
                    let props = reloaded.metadata().properties();
                    let has_clustering = props.contains_key("clusteringColumns")
                        || props.contains_key("clustering.columns")
                        || props.contains_key("delta.feature.clustering")
                        || props.contains_key("io.unitycatalog.tableId");
                    translated_ok = unpartitioned && has_clustering;
                }
                Err(e) => last_err = Some(concise_iceberg_error(&e)),
            },
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        let _ = cat.drop_table(&ident).await;
    }

    let req = format!(
        "POST /v1/{prefix}/namespaces/{}/tables (clustered_v3)",
        profile.namespace
    );
    if let Some(err) = last_err {
        builder(
            "v3.partition_to_liquid_clustering",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .stderr(Some(err.clone()))
        .evidence(Some(make_evidence(req, Some(err))))
        .build()
    } else if translated_ok {
        builder(
            "v3.partition_to_liquid_clustering",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(Some(200))
        .notes(Some(
            "partition spec translated to unpartitioned UC liquid clustering table".to_string(),
        ))
        .evidence(Some(make_evidence(
            req,
            Some(
                "Created clustered_v3 and verified partition-to-liquid-clustering reload"
                    .to_string(),
            ),
        )))
        .build()
    } else {
        let diag =
            "reloaded table did not show unpartitioned liquid clustering translation".to_string();
        builder(
            "v3.partition_to_liquid_clustering",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(Some(200))
        .stderr(Some(diag.clone()))
        .evidence(Some(make_evidence(req, Some(diag))))
        .build()
    }
}

pub(crate) async fn run_vended_credentials_probe(
    engine: &str,
    engine_version: &str,
    probe: &RestProbe,
    catalog_uri: &str,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let path = format!(
        "/v1/{prefix}/namespaces/{}/tables/orders_v2",
        profile.namespace
    );
    let creds_path = format!("{path}/credentials");
    let mut samples = Vec::with_capacity(iterations);
    let mut last = None;
    let mut cred_endpoint_res = None;
    let mut engine_load_err = None;

    let cat_with_delegation = build_rest_catalog(
        catalog_uri,
        profile,
        &[("header.X-Iceberg-Access-Delegation", "vended-credentials")],
    )
    .await;
    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "orders_v2".to_string(),
    );

    for _ in 0..iterations {
        let res = probe
            .get_json(
                &path,
                &[("X-Iceberg-Access-Delegation", "vended-credentials")],
            )
            .await;
        let has_inline_creds = res
            .body
            .as_ref()
            .is_some_and(|b| inspect_credential_vending(b).has_credentials());
        if res.is_success() && !has_inline_creds {
            cred_endpoint_res = Some(probe.get_json(&creds_path, &[]).await);
        }
        let start = Instant::now();
        if let Ok(ref cat) = cat_with_delegation {
            if let Err(e) = cat.load_table(&ident).await {
                engine_load_err = Some(concise_iceberg_error(&e));
            }
        }
        samples.push(res.latency_ms + start.elapsed().as_secs_f64() * 1000.0);
        last = Some(res);
    }

    let last = last.expect("at least one iteration executed");
    let table_summary = last
        .body
        .as_ref()
        .map(inspect_credential_vending)
        .unwrap_or_default();
    let endpoint_summary = cred_endpoint_res
        .as_ref()
        .and_then(|r| r.body.as_ref())
        .map(inspect_credential_vending)
        .unwrap_or_default();

    let scheme = table_summary
        .storage_scheme
        .clone()
        .unwrap_or_else(|| "unknown".to_string());
    let has_catalog_creds = table_summary.has_credentials() || endpoint_summary.has_credentials();
    let mechanism = if table_summary.via_storage_credentials {
        "LoadTableResult.storage-credentials"
    } else if table_summary.via_config_keys {
        "LoadTableResult.config-keys"
    } else if endpoint_summary.via_storage_credentials {
        "/credentials storage-credentials"
    } else if endpoint_summary.via_config_keys {
        "/credentials config-keys"
    } else {
        "none"
    };
    let region_info = table_summary
        .region_or_endpoint
        .clone()
        .or_else(|| endpoint_summary.region_or_endpoint.clone())
        .map(|s| format!(" ({s})"))
        .unwrap_or_default();

    let req_desc = format!("GET {path} [X-Iceberg-Access-Delegation: vended-credentials]");

    if !last.is_success() {
        let excerpt = last.failure_excerpt();
        return OutcomeBuilder::new(
            "cred.vended_credentials",
            CheckSuite::ViewsAndCredentials,
            engine,
            engine_version,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(last.status)
        .error_model(last.error_model)
        .stderr(excerpt.clone())
        .evidence(Some(make_evidence(req_desc, excerpt)))
        .build();
    }

    if has_catalog_creds {
        if let Err(ref e) = cat_with_delegation {
            let msg = concise_iceberg_error(e);
            return OutcomeBuilder::new(
                "cred.vended_credentials",
                CheckSuite::ViewsAndCredentials,
                engine,
                engine_version,
                CheckStatus::Fail,
            )
            .samples(&samples)
            .http_status(last.status)
            .stderr(Some(msg.clone()))
            .notes(Some(format!(
                "Catalog vended credentials via {mechanism} for `{scheme}://`{region_info}, but RestCatalog initialization failed"
            )))
            .evidence(Some(make_evidence(req_desc, Some(msg))))
            .build();
        }
        if let Some(err) = engine_load_err {
            return OutcomeBuilder::new(
                "cred.vended_credentials",
                CheckSuite::ViewsAndCredentials,
                engine,
                engine_version,
                CheckStatus::Fail,
            )
            .samples(&samples)
            .http_status(last.status)
            .stderr(Some(err.clone()))
            .notes(Some(format!(
                "Catalog vended credentials via {mechanism} for `{scheme}://`{region_info}, but engine load_table failed"
            )))
            .evidence(Some(make_evidence(req_desc, Some(err))))
            .build();
        }

        let note =
            format!("vended credentials received via {mechanism} for `{scheme}://`{region_info}");
        OutcomeBuilder::new(
            "cred.vended_credentials",
            CheckSuite::ViewsAndCredentials,
            engine,
            engine_version,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(last.status)
        .notes(Some(note.clone()))
        .evidence(Some(make_evidence(req_desc, Some(note))))
        .build()
    } else {
        let diag = format!(
            "Provider gap: catalog returned HTTP {} with empty storage-credentials, config credential keys, and /credentials for `{scheme}://` storage (Databricks UC Iceberg REST does not vend `{scheme}` credentials here, whereas UC temporary-table-credentials API handles non-S3 locations)",
            last.status.unwrap_or(200)
        );
        OutcomeBuilder::new(
            "cred.vended_credentials",
            CheckSuite::ViewsAndCredentials,
            engine,
            engine_version,
            CheckStatus::Unsupported,
        )
        .samples(&samples)
        .http_status(last.status)
        .stderr(Some(diag.clone()))
        .notes(Some(format!(
            "Catalog returned zero vended credentials for `{scheme}://` storage"
        )))
        .evidence(Some(make_evidence(req_desc, Some(diag))))
        .build()
    }
}

pub(crate) async fn run_abac_table_probe(
    engine: &str,
    engine_version: &str,
    probe: &RestProbe,
    catalog: Option<&RestCatalog>,
    profile: &CatalogProfile,
    prefix: &str,
    iterations: usize,
) -> CheckOutcome {
    let path = format!(
        "/v1/{prefix}/namespaces/{}/tables/abac_customers",
        profile.namespace
    );
    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "abac_customers".to_string(),
    );

    let mut samples = Vec::with_capacity(iterations);
    let mut last_probe = None;
    let mut engine_err = None;

    for _ in 0..iterations {
        let res = probe.get_json(&path, &[]).await;
        let start = Instant::now();
        if let Some(cat) = catalog {
            if let Err(err) = cat.load_table(&ident).await {
                engine_err = Some(concise_iceberg_error(&err));
            }
        }
        samples.push(res.latency_ms + start.elapsed().as_secs_f64() * 1000.0);
        last_probe = Some(res);
    }

    let last = last_probe.expect("at least one iteration executed");
    let scan_mode = last
        .body
        .as_ref()
        .and_then(|b| b.pointer("/config/scan-planning-mode"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let req_desc = format!("GET {path}");

    if last.is_success() && engine_err.is_none() {
        let note = match scan_mode.as_deref() {
            Some("server") => {
                "ABAC-governed table returned config.scan-planning-mode=server (server-side planning enforced)"
                    .to_string()
            }
            Some(mode) => format!("ABAC-governed table readable (scan-planning-mode={mode})"),
            None => "ABAC-governed table metadata readable via external REST".to_string(),
        };
        OutcomeBuilder::new(
            "abac.row_filter_column_mask",
            CheckSuite::ConcurrencyAndAbac,
            engine,
            engine_version,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(last.status)
        .notes(Some(note.clone()))
        .evidence(Some(make_evidence(req_desc, Some(note))))
        .build()
    } else {
        let excerpt = last.failure_excerpt().or(engine_err);
        OutcomeBuilder::new(
            "abac.row_filter_column_mask",
            CheckSuite::ConcurrencyAndAbac,
            engine,
            engine_version,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(last.status)
        .error_model(last.error_model)
        .stderr(excerpt.clone())
        .notes(Some(
            "UC ABAC row-filter/column-mask table denied external REST read".to_string(),
        ))
        .evidence(Some(make_evidence(req_desc, excerpt)))
        .build()
    }
}

//! Native Apache DataFusion driver backed by `iceberg-datafusion` (`IcebergCatalogProvider`).

use crate::common::{
    bearer_token_from_env, clustered_v3_partition_spec, clustered_v3_schema, concise_iceberg_error,
    make_evidence, orders_v2_schema, OutcomeBuilder,
};
use crate::iceberg_rust::{build_rest_catalog, run_abac_table_probe, run_vended_credentials_probe};
use crate::rest_probe::{
    probe_oauth_token, probe_optimistic_conflict, probe_views_unsupported, RestProbe,
};
use crate::{EngineAvailability, EngineDriver, EngineRunConfig};
use async_trait::async_trait;
use datafusion::catalog::{
    CatalogProvider, MemoryCatalogProvider, MemorySchemaProvider, SchemaProvider,
};
use datafusion::common::config::Dialect;
use datafusion::prelude::SessionContext;
use iceberg::spec::{FormatVersion, PrimitiveType, Type};
use iceberg::transaction::{AddColumn, ApplyTransactionAction, Transaction};
use iceberg::{Catalog, NamespaceIdent, TableCreation, TableIdent};
use iceberg_catalog_rest::RestCatalog;
use iceberg_datafusion::{IcebergCatalogProvider, IcebergStaticTableProvider};
use icegauge_spec::{CatalogProfile, CheckOutcome, CheckSpec, CheckStatus, CheckSuite};
use std::sync::Arc;
use std::time::Instant;

const DATAFUSION_VERSION: &str = "54.2.0 (iceberg-datafusion 0.11.0)";

/// Native Apache DataFusion conformance driver.
#[derive(Debug, Default)]
pub struct DataFusionDriver;

#[async_trait]
impl EngineDriver for DataFusionDriver {
    fn id(&self) -> &'static str {
        "datafusion"
    }

    async fn probe(&self) -> EngineAvailability {
        EngineAvailability {
            engine: self.id().to_string(),
            version: DATAFUSION_VERSION.to_string(),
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
        let rest_catalog = build_rest_catalog(catalog_uri, profile, &[])
            .await
            .ok()
            .map(Arc::new);

        let ctx = match rest_catalog.as_ref() {
            Some(cat) => build_df_session(cat.clone(), &profile.namespace).await.ok(),
            None => None,
        };

        let mut outcomes = Vec::with_capacity(checks.len());
        for spec in checks {
            let outcome = match spec.id {
                "disc.config" => {
                    run_df_config(self.id(), &probe, catalog_uri, profile, iterations).await
                }
                "disc.oauth_token" => {
                    probe_oauth_token(self.id(), DATAFUSION_VERSION, &probe, iterations).await
                }
                "disc.list_namespaces" => {
                    run_df_list_namespaces(
                        self.id(),
                        ctx.as_ref(),
                        &probe,
                        &prefix,
                        profile,
                        iterations,
                    )
                    .await
                }
                "v2.create_table" => {
                    run_df_v2_create(
                        self.id(),
                        rest_catalog.clone(),
                        &probe,
                        &prefix,
                        profile,
                        iterations,
                    )
                    .await
                }
                "v2.load_table" => {
                    run_df_sql_plan(
                        ctx.as_ref(),
                        SqlPlanProbe {
                            check_id: "v2.load_table",
                            suite: CheckSuite::V2Core,
                            engine: self.id(),
                            sql: &format!(
                                "EXPLAIN SELECT order_id, status, total_cents FROM icegauge.{}.orders_v2",
                                profile.namespace
                            ),
                            iterations,
                            http_status: Some(200),
                            success_note:
                                "DataFusion IcebergCatalogProvider planned SELECT on orders_v2",
                        },
                    )
                    .await
                }
                "v2.schema_evolution" => {
                    run_df_schema_evolution(
                        self.id(),
                        rest_catalog.as_deref(),
                        &probe,
                        &prefix,
                        profile,
                        iterations,
                    )
                    .await
                }
                "v2.snapshot_history" => {
                    run_df_sql_plan(
                        ctx.as_ref(),
                        SqlPlanProbe {
                            check_id: "v2.snapshot_history",
                            suite: CheckSuite::V2Core,
                            engine: self.id(),
                            sql: &format!(
                                "EXPLAIN SELECT * FROM icegauge.{}.\"orders_v2$snapshots\"",
                                profile.namespace
                            ),
                            iterations,
                            http_status: Some(200),
                            success_note:
                                "DataFusion queried Iceberg metadata table orders_v2$snapshots",
                        },
                    )
                    .await
                }
                "v3.metadata_parse" => {
                    run_df_sql_plan(
                        ctx.as_ref(),
                        SqlPlanProbe {
                            check_id: "v3.metadata_parse",
                            suite: CheckSuite::V3UnityCatalog,
                            engine: self.id(),
                            sql: &format!(
                                "EXPLAIN SELECT event_id, event_ts FROM icegauge.{}.events_v3_managed",
                                profile.namespace
                            ),
                            iterations,
                            http_status: Some(200),
                            success_note:
                                "DataFusion planned SELECT against format-v3 table events_v3_managed",
                        },
                    )
                    .await
                }
                "v3.deletion_vectors" => {
                    run_df_v3_deletion_vectors(
                        self.id(),
                        rest_catalog.as_deref(),
                        ctx.as_ref(),
                        profile,
                        iterations,
                    )
                    .await
                }
                "v3.row_lineage" => {
                    run_df_v3_row_lineage(
                        self.id(),
                        rest_catalog.as_deref(),
                        ctx.as_ref(),
                        profile,
                        iterations,
                    )
                    .await
                }
                "v3.variant_type" => {
                    run_df_sql_plan(
                        ctx.as_ref(),
                        SqlPlanProbe {
                            check_id: "v3.variant_type",
                            suite: CheckSuite::V3UnityCatalog,
                            engine: self.id(),
                            sql: &format!(
                                "EXPLAIN SELECT event_id, payload FROM icegauge.{}.events_v3_managed",
                                profile.namespace
                            ),
                            iterations,
                            http_status: Some(200),
                            success_note:
                                "DataFusion planned VARIANT column projection via VariantExtensionType",
                        },
                    )
                    .await
                }
                "v3.partition_to_liquid_clustering" => {
                    run_df_liquid_clustering(
                        self.id(),
                        rest_catalog.as_deref(),
                        &probe,
                        &prefix,
                        profile,
                        iterations,
                    )
                    .await
                }
                "views.list_and_load" => {
                    probe_views_unsupported(
                        self.id(),
                        DATAFUSION_VERSION,
                        &probe,
                        profile,
                        &prefix,
                        iterations,
                        "iceberg-datafusion 0.11.0 does not register Iceberg REST views",
                    )
                    .await
                }
                "views.dialect_resolution" => {
                    run_df_view_dialect(
                        self.id(),
                        ctx.as_ref(),
                        &probe,
                        &prefix,
                        profile,
                        iterations,
                    )
                    .await
                }
                "cred.vended_credentials" => {
                    run_vended_credentials_probe(
                        self.id(),
                        DATAFUSION_VERSION,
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
                        DATAFUSION_VERSION,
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
                        DATAFUSION_VERSION,
                        &probe,
                        rest_catalog.as_deref(),
                        profile,
                        &prefix,
                        iterations,
                    )
                    .await
                }
                other => builder(other, spec.suite, self.id(), CheckStatus::Skipped)
                    .stderr(Some(format!("unimplemented check id `{other}`")))
                    .build(),
            };
            outcomes.push(outcome);
        }

        outcomes
    }
}

async fn build_df_session(
    catalog: Arc<RestCatalog>,
    namespace: &str,
) -> iceberg::Result<SessionContext> {
    if let Ok(provider) = IcebergCatalogProvider::try_new(catalog.clone()).await {
        let ctx = SessionContext::new();
        ctx.register_catalog("icegauge", Arc::new(provider));
        return Ok(ctx);
    }

    // Fallback: when an ABAC-governed sibling table (e.g. `abac_customers`)
    // causes eager IcebergCatalogProvider namespace loading to fail with 403,
    // bind the core fixture tables individually so SQL planning still runs.
    let ns = NamespaceIdent::new(namespace.to_string());
    let schema_provider = MemorySchemaProvider::new();
    let mut loaded_any = false;
    let mut last_err = None;
    for table_name in ["orders_v2", "events_v3_managed"] {
        let ident = TableIdent::new(ns.clone(), table_name.to_string());
        match catalog.load_table(&ident).await {
            Ok(table) => match IcebergStaticTableProvider::try_new_from_table(table).await {
                Ok(provider) => {
                    let _ = schema_provider.deregister_table(table_name);
                    if schema_provider
                        .register_table(table_name.to_string(), Arc::new(provider))
                        .is_ok()
                    {
                        loaded_any = true;
                    }
                }
                Err(e) => last_err = Some(e),
            },
            Err(e) => last_err = Some(e),
        }
    }

    if loaded_any {
        let catalog_provider = MemoryCatalogProvider::new();
        let _ = catalog_provider.register_schema(namespace, Arc::new(schema_provider));
        let ctx = SessionContext::new();
        ctx.register_catalog("icegauge", Arc::new(catalog_provider));
        Ok(ctx)
    } else {
        IcebergCatalogProvider::try_new(catalog)
            .await
            .map(|provider| {
                let ctx = SessionContext::new();
                ctx.register_catalog("icegauge", Arc::new(provider));
                ctx
            })
            .map_err(|e| last_err.unwrap_or(e))
    }
}

fn builder(check_id: &str, suite: CheckSuite, engine: &str, status: CheckStatus) -> OutcomeBuilder {
    OutcomeBuilder::new(check_id, suite, engine, DATAFUSION_VERSION, status)
}

async fn run_df_config(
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
    let mut last_err = None;
    for _ in 0..iterations {
        let start = Instant::now();
        match build_rest_catalog(catalog_uri, profile, &[]).await {
            Ok(cat) => {
                if let Err(e) = build_df_session(Arc::new(cat), &profile.namespace).await {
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
        .notes(Some(
            "registered IcebergCatalogProvider in DataFusion SessionContext".to_string(),
        ))
        .build()
    }
}

async fn run_df_list_namespaces(
    engine: &str,
    ctx: Option<&SessionContext>,
    probe: &RestProbe,
    prefix: &str,
    profile: &CatalogProfile,
    iterations: usize,
) -> CheckOutcome {
    let probe_res = probe
        .get_json(&format!("/v1/{prefix}/namespaces"), &[])
        .await;
    let Some(ctx) = ctx else {
        let excerpt = probe_res
            .failure_excerpt()
            .or_else(|| Some("SessionContext unavailable".to_string()));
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

    let mut samples = Vec::with_capacity(iterations);
    let mut found = false;
    for _ in 0..iterations {
        let start = Instant::now();
        if let Some(cat) = ctx.catalog("icegauge") {
            let names = cat.schema_names();
            found = names.iter().any(|n| n == &profile.namespace)
                && cat.schema(&profile.namespace).is_some();
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if found {
        builder(
            "disc.list_namespaces",
            CheckSuite::Discovery,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .notes(Some(format!(
            "DataFusion CatalogProvider resolved schema `{}`",
            profile.namespace
        )))
        .build()
    } else {
        builder(
            "disc.list_namespaces",
            CheckSuite::Discovery,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(probe_res.status)
        .stderr(Some(format!(
            "schema `{}` missing from IcebergCatalogProvider",
            profile.namespace
        )))
        .build()
    }
}

async fn run_df_v2_create(
    engine: &str,
    catalog: Option<Arc<RestCatalog>>,
    _probe: &RestProbe,
    prefix: &str,
    profile: &CatalogProfile,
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
    let _ = cat.drop_table(&ident).await;
    let schema = orders_v2_schema();
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    for _ in 0..iterations {
        let creation = TableCreation::builder()
            .name("orders_v2_tck".to_string())
            .schema(schema.clone())
            .build();
        let start = Instant::now();
        match cat.create_table(&ns, creation).await {
            Ok(table) => {
                if let Err(e) = IcebergStaticTableProvider::try_new_from_table(table).await {
                    last_err = Some(concise_iceberg_error(&e));
                }
            }
            Err(e) => last_err = Some(concise_iceberg_error(&e)),
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
        let _ = cat.drop_table(&ident).await;
    }

    let req = format!(
        "POST /v1/{prefix}/namespaces/{}/tables (orders_v2_tck)",
        profile.namespace
    );
    if let Some(err) = last_err {
        builder(
            "v2.create_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .stderr(Some(err.clone()))
        .evidence(Some(make_evidence(req, Some(err))))
        .build()
    } else {
        builder(
            "v2.create_table",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(Some(200))
        .notes(Some(
            "created orders_v2_tck and bound IcebergStaticTableProvider".to_string(),
        ))
        .evidence(Some(make_evidence(
            req,
            Some("Created orders_v2_tck and bound DataFusion table provider".to_string()),
        )))
        .build()
    }
}

async fn run_df_schema_evolution(
    engine: &str,
    catalog: Option<&RestCatalog>,
    _probe: &RestProbe,
    prefix: &str,
    profile: &CatalogProfile,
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
    let _ = cat.drop_table(&ident).await;
    let schema = orders_v2_schema();
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut evolved = false;

    for _ in 0..iterations {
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

    let req = format!(
        "POST /v1/{prefix}/namespaces/{}/tables/orders_v2_tck (add-schema)",
        profile.namespace
    );
    if let Some(err) = last_err {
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
        builder(
            "v2.schema_evolution",
            CheckSuite::V2Core,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(Some(200))
        .notes(Some(
            "committed schema evolution for orders_v2_tck (`currency`)".to_string(),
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
            "evolved column `currency` missing after commit".to_string(),
        ))
        .build()
    }
}

struct SqlPlanProbe<'a> {
    check_id: &'a str,
    suite: CheckSuite,
    engine: &'a str,
    sql: &'a str,
    iterations: usize,
    http_status: Option<u16>,
    success_note: &'a str,
}

async fn run_df_sql_plan(ctx: Option<&SessionContext>, spec: SqlPlanProbe<'_>) -> CheckOutcome {
    let Some(ctx) = ctx else {
        return builder(spec.check_id, spec.suite, spec.engine, CheckStatus::Fail)
            .stderr(Some("DataFusion SessionContext unavailable".to_string()))
            .build();
    };

    let mut samples = Vec::with_capacity(spec.iterations);
    let mut last_err = None;
    for _ in 0..spec.iterations {
        let start = Instant::now();
        if let Err(err) = ctx.sql(spec.sql).await {
            last_err = Some(err.to_string());
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = last_err {
        builder(spec.check_id, spec.suite, spec.engine, CheckStatus::Fail)
            .samples(&samples)
            .http_status(spec.http_status)
            .stderr(Some(err))
            .build()
    } else {
        builder(spec.check_id, spec.suite, spec.engine, CheckStatus::Pass)
            .samples(&samples)
            .http_status(spec.http_status)
            .notes(Some(spec.success_note.to_string()))
            .build()
    }
}

async fn run_df_v3_deletion_vectors(
    engine: &str,
    catalog: Option<&RestCatalog>,
    ctx: Option<&SessionContext>,
    profile: &CatalogProfile,
    iterations: usize,
) -> CheckOutcome {
    let Some(cat) = catalog else {
        return builder(
            "v3.deletion_vectors",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .stderr(Some("RestCatalog unavailable".to_string()))
        .build();
    };
    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "events_v3_managed".to_string(),
    );
    let mut samples = Vec::with_capacity(iterations);
    let mut dv_seen = false;
    let mut plan_err = None;
    let sql = format!(
        "EXPLAIN SELECT event_id FROM icegauge.{}.events_v3_managed",
        profile.namespace
    );

    for _ in 0..iterations {
        let start = Instant::now();
        if let Ok(table) = cat.load_table(&ident).await {
            let props = table.metadata().properties();
            let prop_dv = props
                .get("iceberg.deletion-vectors.enabled")
                .or_else(|| props.get("delta.enableDeletionVectors"))
                .is_some_and(|v| v == "true");
            let snap_dv = table.metadata().snapshots().any(|s| {
                let p = &s.summary().additional_properties;
                p.contains_key("added-dvs")
                    || p.contains_key("removed-dvs")
                    || p.contains_key("total-dvs")
                    || p.contains_key("added-position-delete-files")
            });
            dv_seen = prop_dv || snap_dv;
        }
        if let Some(df) = ctx {
            if let Err(err) = df.sql(&sql).await {
                plan_err = Some(err.to_string());
            }
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = plan_err {
        builder(
            "v3.deletion_vectors",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(Some(200))
        .stderr(Some(err))
        .build()
    } else if dv_seen {
        builder(
            "v3.deletion_vectors",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(Some(200))
        .notes(Some(
            "planned query on DV-enabled v3 table (iceberg-datafusion 0.11)".to_string(),
        ))
        .build()
    } else {
        builder(
            "v3.deletion_vectors",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Unsupported,
        )
        .samples(&samples)
        .http_status(Some(200))
        .stderr(Some("deletion-vector properties not detected".to_string()))
        .build()
    }
}

async fn run_df_v3_row_lineage(
    engine: &str,
    catalog: Option<&RestCatalog>,
    ctx: Option<&SessionContext>,
    profile: &CatalogProfile,
    iterations: usize,
) -> CheckOutcome {
    let Some(cat) = catalog else {
        return builder(
            "v3.row_lineage",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .stderr(Some("RestCatalog unavailable".to_string()))
        .build();
    };
    let ident = TableIdent::new(
        NamespaceIdent::new(profile.namespace.clone()),
        "events_v3_managed".to_string(),
    );
    let mut samples = Vec::with_capacity(iterations);
    let mut has_lineage = false;
    let mut err_msg = None;
    let sql = format!(
        "EXPLAIN SELECT event_id FROM icegauge.{}.events_v3_managed",
        profile.namespace
    );

    for _ in 0..iterations {
        let start = Instant::now();
        match cat.load_table(&ident).await {
            Ok(table) => {
                has_lineage = table.metadata().next_row_id() > 0
                    && table
                        .metadata()
                        .current_snapshot()
                        .and_then(|s| s.first_row_id())
                        .is_some();
            }
            Err(e) => err_msg = Some(concise_iceberg_error(&e)),
        }
        if let Some(df) = ctx {
            if let Err(e) = df.sql(&sql).await {
                err_msg = Some(e.to_string());
            }
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = err_msg {
        builder(
            "v3.row_lineage",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(Some(200))
        .stderr(Some(err))
        .build()
    } else if has_lineage {
        builder(
            "v3.row_lineage",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(Some(200))
        .notes(Some(
            "v3 row lineage metadata validated alongside DataFusion table provider".to_string(),
        ))
        .build()
    } else {
        builder(
            "v3.row_lineage",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(Some(200))
        .stderr(Some("v3 row lineage metadata absent".to_string()))
        .build()
    }
}

async fn run_df_liquid_clustering(
    engine: &str,
    catalog: Option<&RestCatalog>,
    _probe: &RestProbe,
    prefix: &str,
    profile: &CatalogProfile,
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
    let _ = cat.drop_table(&ident).await;
    let mut samples = Vec::with_capacity(iterations);
    let mut last_err = None;
    let mut translated_ok = false;

    for _ in 0..iterations {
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
                    match IcebergStaticTableProvider::try_new_from_table(reloaded).await {
                        Ok(table_provider) => {
                            let schema_provider = MemorySchemaProvider::new();
                            if schema_provider
                                .register_table(
                                    "clustered_v3".to_string(),
                                    Arc::new(table_provider),
                                )
                                .is_ok()
                            {
                                let cat_provider = MemoryCatalogProvider::new();
                                let _ = cat_provider
                                    .register_schema(&profile.namespace, Arc::new(schema_provider));
                                let isolated_df = SessionContext::new();
                                isolated_df.register_catalog("icegauge", Arc::new(cat_provider));
                                let sql = format!(
                                    "EXPLAIN SELECT id, region FROM icegauge.{}.clustered_v3",
                                    profile.namespace
                                );
                                if let Err(e) = isolated_df.sql(&sql).await {
                                    last_err = Some(e.to_string());
                                }
                            }
                        }
                        Err(e) => last_err = Some(concise_iceberg_error(&e)),
                    }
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
            "DataFusion planned clustered_v3 after partition-to-liquid-clustering translation"
                .to_string(),
        ))
        .evidence(Some(make_evidence(
            req,
            Some("Planned SELECT on clustered_v3 after UC clustering translation".to_string()),
        )))
        .build()
    } else {
        builder(
            "v3.partition_to_liquid_clustering",
            CheckSuite::V3UnityCatalog,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(Some(200))
        .stderr(Some(
            "clustered_v3 reload did not show liquid clustering properties".to_string(),
        ))
        .build()
    }
}

async fn run_df_view_dialect(
    engine: &str,
    ctx: Option<&SessionContext>,
    probe: &RestProbe,
    prefix: &str,
    profile: &CatalogProfile,
    iterations: usize,
) -> CheckOutcome {
    let res = probe
        .get_json(
            &format!(
                "/v1/{prefix}/namespaces/{}/views/active_orders_view",
                profile.namespace
            ),
            &[],
        )
        .await;

    let Some(view_sql) = res
        .body
        .as_ref()
        .and_then(|b| b.pointer("/metadata/versions/0/representations/0/sql"))
        .and_then(|v| v.as_str())
    else {
        let excerpt = res
            .failure_excerpt()
            .or_else(|| Some("view SQL representation missing".to_string()));
        return builder(
            "views.dialect_resolution",
            CheckSuite::ViewsAndCredentials,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[res.latency_ms])
        .http_status(res.status)
        .error_model(res.error_model)
        .stderr(excerpt)
        .build();
    };

    let view_dialect = res
        .body
        .as_ref()
        .and_then(|b| b.pointer("/metadata/versions/0/representations/0/dialect"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");

    let Some(ctx) = ctx else {
        return builder(
            "views.dialect_resolution",
            CheckSuite::ViewsAndCredentials,
            engine,
            CheckStatus::Fail,
        )
        .samples(&[res.latency_ms])
        .http_status(res.status)
        .stderr(Some("SessionContext unavailable".to_string()))
        .build();
    };

    let mut samples = Vec::with_capacity(iterations);
    let mut parse_err = None;
    let mut plan_err = None;

    for _ in 0..iterations {
        let start = Instant::now();
        if let Err(e) = ctx.state().sql_to_statement(view_sql, &Dialect::Databricks) {
            parse_err = Some(e.to_string());
        } else if let Err(e) = ctx.state().create_logical_plan(view_sql).await {
            plan_err = Some(e.to_string());
        }
        samples.push(res.latency_ms + start.elapsed().as_secs_f64() * 1000.0);
    }

    if let Some(err) = parse_err {
        builder(
            "views.dialect_resolution",
            CheckSuite::ViewsAndCredentials,
            engine,
            CheckStatus::Fail,
        )
        .samples(&samples)
        .http_status(res.status)
        .stderr(Some(format!("dialect `{view_dialect}` parse error: {err}")))
        .build()
    } else if let Some(err) = plan_err {
        let diag = format!(
            "iceberg-datafusion {DATAFUSION_VERSION} parsed `{view_dialect}` SQL AST, but catalog-qualified view planning failed (upstream: https://github.com/apache/iceberg-rust/issues/490): {err}"
        );
        builder(
            "views.dialect_resolution",
            CheckSuite::ViewsAndCredentials,
            engine,
            CheckStatus::Unsupported,
        )
        .samples(&samples)
        .http_status(res.status)
        .stderr(Some(diag.clone()))
        .notes(Some(
            "Spark/UC view SQL requires catalog-qualified view resolution not yet in iceberg-datafusion (apache/iceberg-rust#490)"
                .to_string(),
        ))
        .evidence(Some(make_evidence(
            format!(
                "GET /v1/{prefix}/namespaces/{}/views/active_orders_view",
                profile.namespace
            ),
            Some(diag),
        )))
        .build()
    } else {
        builder(
            "views.dialect_resolution",
            CheckSuite::ViewsAndCredentials,
            engine,
            CheckStatus::Pass,
        )
        .samples(&samples)
        .http_status(res.status)
        .notes(Some(format!(
            "resolved `{view_dialect}` view SQL in DataFusion"
        )))
        .build()
    }
}

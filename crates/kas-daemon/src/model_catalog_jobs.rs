//! Model catalog service wiring and background refresh jobs.

use kas_app::{
    AppError, AppEvent, Deps, EventBus, EventStream, ModelCatalogService, ProviderAvailability,
    ProviderSetupService, ProviderSetupState,
};
use kas_domain::ProviderId;
use kas_providers::{AcpConnector, AcpModelDiscovery};
use kas_store::Store;
use std::sync::Arc;
use std::time::Duration;

/// Builds the catalog service and starts background refresh tasks.
pub(crate) fn wire_model_catalog(
    deps: &Deps,
    store: &Store,
    connector: &AcpConnector,
    provider_setup: &Arc<ProviderSetupService>,
) -> Arc<ModelCatalogService> {
    let model_catalog = build_model_catalog(deps, store, connector, Arc::clone(provider_setup));
    spawn_model_catalog_jobs(
        Arc::clone(&model_catalog),
        Arc::clone(provider_setup),
        Arc::clone(&deps.bus),
        Arc::clone(&deps.connector),
    );
    model_catalog
}

fn build_model_catalog(
    deps: &Deps,
    store: &Store,
    connector: &AcpConnector,
    provider_setup: Arc<ProviderSetupService>,
) -> Arc<ModelCatalogService> {
    let discovery = Arc::new(AcpModelDiscovery::new(
        connector.registry(),
        Arc::clone(&deps.launch),
    ));
    Arc::new(ModelCatalogService::new(
        Arc::clone(&deps.connector),
        Arc::new(store.model_catalogs()),
        discovery,
        provider_setup,
        Arc::clone(&deps.clock),
        Arc::clone(&deps.bus),
    ))
}

fn spawn_model_catalog_jobs(
    catalog: Arc<ModelCatalogService>,
    setup: Arc<ProviderSetupService>,
    bus: Arc<dyn EventBus>,
    connector: Arc<dyn kas_app::AgentConnector>,
) {
    let startup_catalog = Arc::clone(&catalog);
    let startup_connector = Arc::clone(&connector);
    tokio::spawn(async move {
        refresh_all_stale(&startup_catalog, startup_connector.as_ref()).await;
    });
    let event_catalog = Arc::clone(&catalog);
    tokio::spawn(async move {
        let mut stream = bus.subscribe();
        while let Some(event) = EventStream::next(stream.as_mut()).await {
            let AppEvent::ProviderStateChanged { status } = event else {
                continue;
            };
            if status.state != ProviderSetupState::Ready {
                continue;
            }
            log_refresh_result(
                &status.provider,
                event_catalog.refresh_if_stale(&status.provider).await,
            );
        }
    });
    let tick_catalog = catalog;
    let tick_setup = setup;
    let tick_connector = connector;
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_hours(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            for info in tick_connector.providers() {
                if info.availability != ProviderAvailability::Available {
                    continue;
                }
                let Ok(status) = tick_setup.status(&info.id).await else {
                    continue;
                };
                if status.state != ProviderSetupState::Ready {
                    continue;
                }
                log_refresh_result(&info.id, tick_catalog.refresh_if_stale(&info.id).await);
            }
        }
    });
}

async fn refresh_all_stale(catalog: &ModelCatalogService, connector: &dyn kas_app::AgentConnector) {
    for info in connector.providers() {
        if info.availability != ProviderAvailability::Available {
            continue;
        }
        log_refresh_result(&info.id, catalog.refresh_if_stale(&info.id).await);
    }
}

fn log_refresh_result<T>(provider: &ProviderId, result: Result<T, AppError>) {
    if let Err(err) = result {
        tracing::warn!(
            provider = %provider,
            error_kind = app_error_kind(&err),
            "model catalog refresh failed"
        );
    }
}

fn app_error_kind(err: &AppError) -> &'static str {
    match err {
        AppError::Domain(_) => "domain",
        AppError::NotFound { .. } => "not_found",
        AppError::AlreadyExists { .. } => "already_exists",
        AppError::Storage(_) => "storage",
        AppError::Provider(_) => "provider",
        AppError::Runtime(_) => "runtime",
        AppError::Validation(_) => "validation",
        AppError::Busy(_) => "busy",
        AppError::Conflict(_) => "conflict",
        AppError::Cancelled(_) => "cancelled",
    }
}

//! Live and stored provider model catalogs.

use super::ProviderSetupService;
use crate::events::{AppEvent, EventBus};
use crate::ports::{
    AgentConnector, Clock, ModelCatalogRepo, ModelCatalogSource, ModelDiscovery, ModelOption,
    ProviderSetupState, StoredModelCatalog, Timestamp,
};
use crate::services::lock;
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use time::Duration as TimeDuration;
use tokio::sync::broadcast;

/// How long a discovered catalog stays fresh before background refresh.
pub const CATALOG_STALE_AFTER: TimeDuration = TimeDuration::hours(24);

/// Catalog returned to callers (stored discovery or connector fallback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCatalogView {
    /// Provider this view describes.
    pub provider: ProviderId,
    /// Selectable models.
    pub models: Vec<ModelOption>,
    /// Whether the list is discovered or the static fallback.
    pub source: ModelCatalogSource,
    /// Discovery time when [`Self::source`] is [`ModelCatalogSource::Discovered`].
    pub discovered_at: Option<Timestamp>,
}

/// Loads, refreshes and serves per-provider model catalogs.
pub struct ModelCatalogService {
    inflight: Arc<Mutex<HashMap<String, broadcast::Sender<AppResult<ModelCatalogView>>>>>,
    connector: Arc<dyn AgentConnector>,
    repo: Arc<dyn ModelCatalogRepo>,
    discovery: Arc<dyn ModelDiscovery>,
    setup: Arc<ProviderSetupService>,
    clock: Arc<dyn Clock>,
    bus: Arc<dyn EventBus>,
}

impl ModelCatalogService {
    /// Builds a service over connector fallback, storage and live discovery.
    #[must_use]
    pub fn new(
        connector: Arc<dyn AgentConnector>,
        repo: Arc<dyn ModelCatalogRepo>,
        discovery: Arc<dyn ModelDiscovery>,
        setup: Arc<ProviderSetupService>,
        clock: Arc<dyn Clock>,
        bus: Arc<dyn EventBus>,
    ) -> Self {
        let slots = Arc::new(Mutex::new(HashMap::new()));
        Self {
            inflight: slots,
            bus,
            clock,
            setup,
            discovery,
            repo,
            connector,
        }
    }

    /// Returns the stored catalog, or the connector fallback when nothing is stored.
    ///
    /// # Errors
    /// Propagates connector or storage failures.
    pub async fn catalog(&self, provider: &ProviderId) -> AppResult<ModelCatalogView> {
        current_catalog(Some(self.repo.as_ref()), self.connector.as_ref(), provider).await
    }

    /// Catalog of a Ready provider; `None` when setup is not Ready.
    ///
    /// Uses the same Ready check as [`Self::refresh`].
    ///
    /// # Errors
    /// Propagates setup status, connector, or storage failures.
    pub async fn catalog_if_ready(
        &self,
        provider: &ProviderId,
    ) -> AppResult<Option<ModelCatalogView>> {
        let status = self.setup.status(provider).await?;
        if status.state != ProviderSetupState::Ready {
            return Ok(None);
        }
        self.catalog(provider).await.map(Some)
    }

    /// Runs discovery when the provider is Ready; saves and emits on success.
    ///
    /// Concurrent calls for the same provider share one discovery process. Discovery runs in a
    /// spawned task so a dropped/aborted caller cannot leave a stuck `inflight` entry.
    ///
    /// # Errors
    /// [`AppError::Validation`] when not Ready; discovery/storage failures otherwise.
    /// On discovery failure the previous stored list is kept.
    pub async fn refresh(&self, provider: &ProviderId) -> AppResult<ModelCatalogView> {
        let status = self.setup.status(provider).await?;
        if status.state != ProviderSetupState::Ready {
            return Err(AppError::Validation(format!("sign in to {provider} first")));
        }
        let key = provider.as_str().to_owned();
        let mut rx = {
            let mut map = lock(&self.inflight);
            if let Some(tx) = map.get(&key) {
                tx.subscribe()
            } else {
                let (tx, rx) = broadcast::channel(1);
                map.insert(key.clone(), tx.clone());
                drop(map);
                let job = RefreshJob {
                    provider: provider.clone(),
                    provider_version: status.version.clone(),
                    repo: Arc::clone(&self.repo),
                    discovery: Arc::clone(&self.discovery),
                    clock: Arc::clone(&self.clock),
                    bus: Arc::clone(&self.bus),
                    guard: InflightGuard {
                        map: Arc::clone(&self.inflight),
                        key: key.clone(),
                    },
                    tx,
                };
                tokio::spawn(job.run());
                rx
            }
        };
        match rx.recv().await {
            Ok(result) => result,
            Err(broadcast::error::RecvError::Closed | broadcast::error::RecvError::Lagged(_)) => {
                self.catalog(provider).await
            }
        }
    }

    /// Refreshes when Ready and the stored catalog is missing, version-mismatched, or stale.
    ///
    /// # Errors
    /// Same as [`Self::refresh`] when a refresh runs.
    pub async fn refresh_if_stale(
        &self,
        provider: &ProviderId,
    ) -> AppResult<Option<ModelCatalogView>> {
        let status = self.setup.status(provider).await?;
        if status.state != ProviderSetupState::Ready {
            return Ok(None);
        }
        let stored = self.repo.load(provider).await?;
        if !is_stale(stored.as_ref(), status.version.as_deref(), self.clock.now()) {
            return Ok(None);
        }
        self.refresh(provider).await.map(Some)
    }
}

/// The catalog every reader sees: the stored discovered list, else the connector fallback.
///
/// # Errors
/// Propagates connector or storage failures.
pub(crate) async fn current_catalog(
    repo: Option<&dyn ModelCatalogRepo>,
    connector: &dyn AgentConnector,
    provider: &ProviderId,
) -> AppResult<ModelCatalogView> {
    if let Some(repo) = repo
        && let Some(stored) = repo.load(provider).await?
    {
        return Ok(view_from_stored(stored));
    }
    Ok(ModelCatalogView {
        provider: provider.clone(),
        models: connector.models(provider)?,
        source: ModelCatalogSource::Fallback,
        discovered_at: None,
    })
}

struct RefreshJob {
    provider: ProviderId,
    provider_version: Option<String>,
    repo: Arc<dyn ModelCatalogRepo>,
    discovery: Arc<dyn ModelDiscovery>,
    clock: Arc<dyn Clock>,
    bus: Arc<dyn EventBus>,
    guard: InflightGuard,
    tx: broadcast::Sender<AppResult<ModelCatalogView>>,
}

impl RefreshJob {
    async fn run(self) {
        let result = run_refresh(
            &self.provider,
            self.provider_version,
            self.discovery.as_ref(),
            self.repo.as_ref(),
            self.clock.as_ref(),
            self.bus.as_ref(),
        )
        .await;
        let _ = self.tx.send(result);
        drop(self.guard);
    }
}

/// Removes the provider's `inflight` sender when dropped (including on panic / cancel of the job).
struct InflightGuard {
    map: Arc<Mutex<HashMap<String, broadcast::Sender<AppResult<ModelCatalogView>>>>>,
    key: String,
}

impl Drop for InflightGuard {
    fn drop(&mut self) {
        lock(&self.map).remove(&self.key);
    }
}

async fn run_refresh(
    provider: &ProviderId,
    provider_version: Option<String>,
    discovery: &dyn ModelDiscovery,
    repo: &dyn ModelCatalogRepo,
    clock: &dyn Clock,
    bus: &dyn EventBus,
) -> AppResult<ModelCatalogView> {
    let models = discovery.discover(provider).await?;
    if models.is_empty() {
        return Err(AppError::Provider(format!(
            "provider `{provider}` returned no models"
        )));
    }
    let catalog = StoredModelCatalog {
        provider: provider.clone(),
        models,
        provider_version,
        discovered_at: clock.now(),
    };
    repo.save(&catalog).await?;
    bus.publish(AppEvent::ProviderModelsChanged {
        provider: provider.clone(),
    });
    Ok(view_from_stored(catalog))
}

fn view_from_stored(stored: StoredModelCatalog) -> ModelCatalogView {
    ModelCatalogView {
        provider: stored.provider,
        models: stored.models,
        source: ModelCatalogSource::Discovered,
        discovered_at: Some(stored.discovered_at),
    }
}

fn is_stale(
    stored: Option<&StoredModelCatalog>,
    current_version: Option<&str>,
    now: Timestamp,
) -> bool {
    let Some(stored) = stored else {
        return true;
    };
    if stored.provider_version.as_deref() != current_version {
        return true;
    }
    now - stored.discovered_at >= CATALOG_STALE_AFTER
}

#[cfg(test)]
mod tests {
    use super::is_stale;
    use crate::ports::{ModelOption, StoredModelCatalog};
    use kas_domain::{ModelId, ProviderId};
    use time::{Duration, OffsetDateTime};

    fn catalog(version: Option<&str>, at: OffsetDateTime) -> StoredModelCatalog {
        StoredModelCatalog {
            provider: ProviderId::new("claude").expect("id"),
            models: vec![ModelOption {
                id: ModelId::new("opus").expect("model"),
                display_name: None,
                reasoning_efforts: Vec::new(),
            }],
            provider_version: version.map(str::to_owned),
            discovered_at: at,
        }
    }

    #[test]
    fn stale_when_missing_or_version_or_old() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::hours(48);
        assert!(is_stale(None, Some("1"), now));
        let fresh = catalog(Some("1"), now - Duration::hours(1));
        assert!(!is_stale(Some(&fresh), Some("1"), now));
        assert!(is_stale(Some(&fresh), Some("2"), now));
        let old = catalog(Some("1"), now - Duration::hours(25));
        assert!(is_stale(Some(&old), Some("1"), now));
    }
}

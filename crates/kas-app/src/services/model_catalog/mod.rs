//! Live and stored provider model catalogs.

mod backoff;

use super::{ProviderSetupService, SingleFlight};
use crate::events::{AppEvent, EventBus};
use crate::ports::{
    AgentConnector, Clock, ModelCatalogRepo, ModelCatalogSource, ModelDiscovery, ModelOption,
    ProviderSetupState, ProviderSetupStatus, StoredModelCatalog, Timestamp,
};
use crate::{AppError, AppResult};
use backoff::{DiscoveryBackoff, DiscoveryInputs};
use kas_domain::ProviderId;
use std::sync::Arc;
use time::Duration as TimeDuration;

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
    discovering: SingleFlight<AppResult<ModelCatalogView>>,
    backoff: Arc<DiscoveryBackoff>,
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
        Self {
            discovering: SingleFlight::default(),
            backoff: Arc::default(),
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
    /// Concurrent calls for the same provider share one discovery process. This is the call for
    /// a user who asks now: it does not wait after earlier failures.
    ///
    /// # Errors
    /// [`AppError::Validation`] when not Ready; discovery/storage failures otherwise.
    /// On discovery failure the previous stored list is kept.
    pub async fn refresh(&self, provider: &ProviderId) -> AppResult<ModelCatalogView> {
        let status = self.setup.status(provider).await?;
        if status.state != ProviderSetupState::Ready {
            return Err(AppError::Validation(format!("sign in to {provider} first")));
        }
        self.discover(provider, &status).await
    }

    /// Refreshes when Ready and the stored catalog is missing, version-mismatched, or stale.
    ///
    /// After a failed discovery this waits longer each time before it tries again, until the
    /// provider is signed in anew or its binary, version or account changes.
    ///
    /// # Errors
    /// Same as [`Self::refresh`] when a refresh runs.
    pub async fn refresh_if_stale(
        &self,
        provider: &ProviderId,
    ) -> AppResult<Option<ModelCatalogView>> {
        let status = self.setup.status(provider).await?;
        if status.state != ProviderSetupState::Ready {
            self.backoff.clear(provider);
            return Ok(None);
        }
        let stored = self.repo.load(provider).await?;
        let now = self.clock.now();
        let inputs = DiscoveryInputs::new(&status, self.setup.change_count(provider));
        if !is_stale(stored.as_ref(), status.version.as_deref(), now)
            || self.backoff.waiting(provider, &inputs, now)
        {
            return Ok(None);
        }
        self.discover(provider, &status).await.map(Some)
    }

    async fn discover(
        &self,
        provider: &ProviderId,
        status: &ProviderSetupStatus,
    ) -> AppResult<ModelCatalogView> {
        let changes = self.setup.change_count(provider);
        let job = RefreshJob {
            inputs: DiscoveryInputs::new(status, changes),
            provider: provider.clone(),
            provider_version: status.version.clone(),
            repo: Arc::clone(&self.repo),
            discovery: Arc::clone(&self.discovery),
            clock: Arc::clone(&self.clock),
            bus: Arc::clone(&self.bus),
            backoff: Arc::clone(&self.backoff),
        };
        // A discovery started before a sign-in or a new binary is not this caller's.
        let key = format!("{provider}#{changes}");
        match self.discovering.run(key, || job.run()).await {
            Some(result) => result,
            None => self.catalog(provider).await,
        }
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
    inputs: DiscoveryInputs,
    repo: Arc<dyn ModelCatalogRepo>,
    discovery: Arc<dyn ModelDiscovery>,
    clock: Arc<dyn Clock>,
    bus: Arc<dyn EventBus>,
    backoff: Arc<DiscoveryBackoff>,
}

impl RefreshJob {
    async fn run(self) -> AppResult<ModelCatalogView> {
        let result = run_refresh(
            &self.provider,
            self.provider_version,
            self.discovery.as_ref(),
            self.repo.as_ref(),
            self.clock.as_ref(),
            self.bus.as_ref(),
        )
        .await;
        match &result {
            Ok(_) => self.backoff.clear(&self.provider),
            Err(_) => self
                .backoff
                .failed(&self.provider, self.inputs, self.clock.now()),
        }
        result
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

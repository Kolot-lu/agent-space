//! Generic ACP connector: spawns a provider profile binary and speaks ACP over stdio.

mod compaction;
mod config;
mod discover;
pub(crate) mod env_guard;
mod load;
mod map;
mod map_permission;
mod map_tool;
mod mcp;
mod mcp_calls;
mod permission;
mod quota;
mod ready;
#[cfg(test)]
mod replay;
mod session;
mod spawn;
mod start;
pub(crate) mod stdio;
pub mod steering;
mod usage_probe;

pub use discover::{AcpModelDiscovery, DISCOVERY_TIMEOUT};
pub use usage_probe::AcpAccountUsageProbe;

use crate::error::into_app_result;
use crate::registry::ProviderRegistry;
use kas_app::{
    AgentConnector, AgentSession, AppError, AppResult, EventSink, LaunchSpec, ProcessSpawner,
    SettingsRepo,
};
use kas_domain::ProviderId;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// ACP-backed [`AgentConnector`].
///
/// Construct with [`AcpConnector::new`] or the test helper [`AcpConnector::fake`].
pub struct AcpConnector {
    registry: ProviderRegistry,
    settings: Option<Arc<dyn SettingsRepo>>,
    quota_refresh: Duration,
}

impl AcpConnector {
    /// Creates a connector that resolves providers through `registry`.
    #[must_use]
    pub fn new(registry: ProviderRegistry) -> Self {
        Self {
            registry,
            settings: None,
            quota_refresh: quota::DEFAULT_QUOTA_REFRESH,
        }
    }

    /// Clones the underlying registry (for pairing with [`AcpModelDiscovery`]).
    #[must_use]
    pub fn registry(&self) -> ProviderRegistry {
        self.registry.clone()
    }

    /// Starts provider processes through `spawner` (sets it on the registry).
    #[must_use]
    pub fn with_spawner(mut self, spawner: Arc<dyn ProcessSpawner>) -> Self {
        self.registry = self.registry.with_spawner(spawner);
        self
    }

    /// Uses stored provider binaries when doctor checks resolve a CLI.
    #[must_use]
    pub fn with_settings(mut self, settings: Arc<dyn SettingsRepo>) -> Self {
        self.settings = Some(settings);
        self
    }

    /// Test helper: registry with only `fake`, launching `binary`.
    ///
    /// # Errors
    /// Returns [`AppError::Provider`] when the fake profile cannot be built.
    pub fn fake(binary: impl Into<PathBuf>) -> AppResult<Self> {
        let registry = ProviderRegistry::with_fake(binary.into()).map_err(AppError::from)?;
        Ok(Self::new(registry))
    }

    /// Sets `FAKE_ACP_SCRIPT` on the registered fake profile (for tests).
    ///
    /// # Errors
    /// Returns [`AppError::Provider`] when `fake` is not registered.
    pub fn with_fake_script(mut self, script: impl Into<PathBuf>) -> AppResult<Self> {
        let provider = ProviderId::new("fake").map_err(AppError::from)?;
        let profile = self.registry.get_mut(&provider).map_err(AppError::from)?;
        *profile = profile.clone().with_script(script.into());
        Ok(self)
    }

    /// Overrides the `quota/status` refresh interval (tests use a short value).
    #[must_use]
    pub fn with_quota_refresh(mut self, interval: Duration) -> Self {
        self.quota_refresh = interval;
        self
    }
}

#[async_trait::async_trait]
impl AgentConnector for AcpConnector {
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        crate::connector_catalog::reject_if_planned(&spec.model.provider)?;
        into_app_result(start::start_session(&self.registry, spec, sink, self.quota_refresh).await)
    }

    fn supports_resume(&self, provider: &ProviderId) -> bool {
        self.registry
            .get(provider)
            .is_ok_and(|profile| !profile.uses_headless() && profile.supports_load())
    }

    async fn check(&self, provider: &ProviderId) -> kas_app::ProviderHealth {
        if let Some(health) = crate::connector_catalog::planned_check(provider) {
            return health;
        }
        let chosen = match &self.settings {
            Some(settings) => settings.provider_binary(provider).await.ok().flatten(),
            None => None,
        };
        self.registry
            .check_health(provider, chosen.as_deref())
            .await
    }

    crate::connector_catalog::impl_registry_connector_catalog!();
}

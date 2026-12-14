//! Provider setup: install detection, chosen binary and API keys.

mod classify;

use crate::events::{AppEvent, EventBus};
use crate::ports::{
    AgentConnector, ProviderAvailability, ProviderSetup, ProviderSetupStatus, SecretStore,
    SettingsRepo,
};
use crate::{AppError, AppResult, provider_not_supported_yet};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::path::PathBuf;
use std::sync::Arc;

/// Setup snapshots for available providers, persisted binary choice and API keys.
pub struct ProviderSetupService {
    connector: Arc<dyn AgentConnector>,
    setup: Arc<dyn ProviderSetup>,
    secrets: Arc<dyn SecretStore>,
    settings: Arc<dyn SettingsRepo>,
    bus: Arc<dyn EventBus>,
}

impl ProviderSetupService {
    /// Builds a service over the catalog connector, detection port, keychain and settings.
    #[must_use]
    pub fn new(
        connector: Arc<dyn AgentConnector>,
        setup: Arc<dyn ProviderSetup>,
        secrets: Arc<dyn SecretStore>,
        settings: Arc<dyn SettingsRepo>,
        bus: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            connector,
            setup,
            secrets,
            settings,
            bus,
        }
    }

    /// Status of every available provider, in catalog order.
    ///
    /// Planned providers are omitted.
    ///
    /// # Errors
    /// Returns storage, keychain or probe failures.
    pub async fn status_all(&self) -> AppResult<Vec<ProviderSetupStatus>> {
        let mut statuses = Vec::new();
        for info in self.connector.providers() {
            if info.availability != ProviderAvailability::Available {
                continue;
            }
            statuses.push(self.status(&info.id).await?);
        }
        Ok(statuses)
    }

    /// Status of one provider.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] for a planned provider, [`AppError::NotFound`] when the
    /// provider is not in the catalog, or storage/probe failures.
    pub async fn status(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        self.assemble(provider, None).await
    }

    /// Persists `path` as the binary for `provider` and returns the new status.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::status`], plus storage failures from the save.
    pub async fn use_binary(
        &self,
        provider: &ProviderId,
        path: PathBuf,
    ) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        self.settings.save_provider_binary(provider, &path).await?;
        let status = self.assemble(provider, Some(path)).await?;
        self.publish(status.clone());
        Ok(status)
    }

    /// Stores an API key for `provider` and returns the new status.
    ///
    /// The key is not included in the returned snapshot or the published event.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::status`], plus keychain failures.
    pub async fn set_api_key(
        &self,
        provider: &ProviderId,
        key: SecretValue,
    ) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        self.secrets
            .set(&SecretKey::provider_api_key(provider), key)?;
        let status = self.assemble(provider, None).await?;
        self.publish(status.clone());
        Ok(status)
    }

    /// Removes the API key for `provider` and returns the new status.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::status`], plus keychain failures.
    pub async fn clear_api_key(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        self.secrets
            .delete(&SecretKey::provider_api_key(provider))?;
        let status = self.assemble(provider, None).await?;
        self.publish(status.clone());
        Ok(status)
    }

    async fn assemble(
        &self,
        provider: &ProviderId,
        probed_path: Option<PathBuf>,
    ) -> AppResult<ProviderSetupStatus> {
        let observed = match probed_path {
            Some(path) => self.setup.use_binary(provider, path).await?,
            None => self.setup.status(provider).await?,
        };
        let chosen = self.settings.provider_binary(provider).await?;
        let has_api_key = self
            .secrets
            .get(&SecretKey::provider_api_key(provider))?
            .is_some();
        Ok(classify::classify_setup(
            provider.clone(),
            &observed,
            chosen.as_deref(),
            has_api_key,
        ))
    }

    fn ensure_available(&self, provider: &ProviderId) -> AppResult<()> {
        match self
            .connector
            .providers()
            .into_iter()
            .find(|info| &info.id == provider)
        {
            Some(info) if info.availability == ProviderAvailability::Planned => {
                Err(provider_not_supported_yet(provider))
            }
            Some(_) => Ok(()),
            None => Err(AppError::NotFound {
                entity: "provider",
                id: provider.as_str().to_owned(),
            }),
        }
    }

    fn publish(&self, status: ProviderSetupStatus) {
        self.bus.publish(AppEvent::ProviderStateChanged { status });
    }
}

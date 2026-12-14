//! Provider setup: install detection, chosen binary, API keys and app-managed installs.

mod classify;
mod install;

use crate::events::{AppEvent, EventBus};
use crate::ports::{
    AgentConnector, ArtifactFetcher, InstallPlanner, ProviderAvailability, ProviderSetup,
    ProviderSetupState, ProviderSetupStatus, SecretStore, SettingsRepo, SetupProblem,
};
use crate::{AppError, AppResult, provider_not_supported_yet};
use install::ActiveInstall;
use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Install planner, fetcher and the app-managed providers root.
pub struct ProviderInstallPorts {
    /// Resolves download plans for a provider.
    pub planner: Arc<dyn InstallPlanner>,
    /// Downloads and unpacks artifacts.
    pub fetcher: Arc<dyn ArtifactFetcher>,
    /// `<data>/providers` directory owned by the app.
    pub providers_root: PathBuf,
}

/// Setup snapshots for available providers, persisted binary choice, API keys and installs.
pub struct ProviderSetupService {
    connector: Arc<dyn AgentConnector>,
    setup: Arc<dyn ProviderSetup>,
    secrets: Arc<dyn SecretStore>,
    settings: Arc<dyn SettingsRepo>,
    bus: Arc<dyn EventBus>,
    planner: Arc<dyn InstallPlanner>,
    fetcher: Arc<dyn ArtifactFetcher>,
    providers_root: PathBuf,
    installs: Arc<Mutex<HashMap<String, ActiveInstall>>>,
    last_problems: Arc<Mutex<HashMap<String, SetupProblem>>>,
}

impl ProviderSetupService {
    /// Builds a service over detection, keychain, settings and install adapters.
    #[must_use]
    pub fn new(
        connector: Arc<dyn AgentConnector>,
        setup: Arc<dyn ProviderSetup>,
        secrets: Arc<dyn SecretStore>,
        settings: Arc<dyn SettingsRepo>,
        bus: Arc<dyn EventBus>,
        install: ProviderInstallPorts,
    ) -> Self {
        Self {
            connector,
            setup,
            secrets,
            settings,
            bus,
            planner: install.planner,
            fetcher: install.fetcher,
            providers_root: install.providers_root,
            installs: Arc::new(Mutex::new(HashMap::new())),
            last_problems: Arc::new(Mutex::new(HashMap::new())),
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
        if let Some(installing) = self.installing_overlay(provider) {
            return Ok(installing);
        }
        let mut status = self.assemble(provider, None).await?;
        self.apply_last_problem(provider, &mut status);
        Ok(status)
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
        self.clear_last_problem(provider);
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
            &self.providers_root,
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

    fn clear_last_problem(&self, provider: &ProviderId) {
        self.last_problems
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(provider.as_str());
    }

    fn apply_last_problem(&self, provider: &ProviderId, status: &mut ProviderSetupStatus) {
        if status.state == ProviderSetupState::Ready
            || status.state == ProviderSetupState::NeedsSignIn
            || status.state == ProviderSetupState::Installing
        {
            return;
        }
        let problems = self
            .last_problems
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(problem) = problems.get(provider.as_str()) {
            status.state = ProviderSetupState::Problem;
            status.problem = Some(problem.clone());
        }
    }
}

/// Shared path check used by classify.
pub(crate) fn path_is_app_managed(path: &Path, providers_root: &Path) -> bool {
    install::is_under_providers_root(path, providers_root)
}

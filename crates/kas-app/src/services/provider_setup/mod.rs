//! Provider setup: install detection, chosen binary, API keys, installs and sign-in.

mod busy_job;
mod classify;
mod install;
mod sign_in;
mod status_overlay;

use crate::events::{AppEvent, EventBus};
use crate::ports::{
    AgentConnector, ArtifactFetcher, CancelFlag, InstallPlanner, ProviderAuth,
    ProviderAvailability, ProviderSetup, ProviderSetupState, ProviderSetupStatus, SecretStore,
    SettingsRepo, SetupProblem, UrlOpener,
};
use crate::{AppError, AppResult, provider_not_supported_yet};
use install::ActiveInstall;
use kas_domain::{ProviderId, SecretKey, SecretValue};
use sign_in::SignInTiming;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use sign_in::ProviderAuthPorts;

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
    auth: Arc<dyn ProviderAuth>,
    opener: Arc<dyn UrlOpener>,
    installs: Arc<Mutex<HashMap<String, ActiveInstall>>>,
    last_problems: Arc<Mutex<HashMap<String, SetupProblem>>>,
    sign_in_poll: Duration,
    sign_in_timeout: Duration,
}

impl ProviderSetupService {
    /// Builds a service over detection, keychain, settings and install adapters.
    ///
    /// Sign-in ports default to unconfigured stubs; call [`Self::with_auth`] to wire them.
    #[must_use]
    pub fn new(
        connector: Arc<dyn AgentConnector>,
        setup: Arc<dyn ProviderSetup>,
        secrets: Arc<dyn SecretStore>,
        settings: Arc<dyn SettingsRepo>,
        bus: Arc<dyn EventBus>,
        install: ProviderInstallPorts,
    ) -> Self {
        let timing = SignInTiming::default();
        Self {
            connector,
            setup,
            secrets,
            settings,
            bus,
            planner: install.planner,
            fetcher: install.fetcher,
            providers_root: install.providers_root,
            auth: Arc::new(UnconfiguredProviderAuth),
            opener: Arc::new(NoopUrlOpener),
            installs: Arc::new(Mutex::new(HashMap::new())),
            last_problems: Arc::new(Mutex::new(HashMap::new())),
            sign_in_poll: timing.poll,
            sign_in_timeout: timing.timeout,
        }
    }

    /// Wires provider login / logout and the URL opener.
    #[must_use]
    pub fn with_auth(mut self, ports: ProviderAuthPorts) -> Self {
        self.auth = ports.auth;
        self.opener = ports.opener;
        self
    }

    /// Overrides sign-in poll / timeout (tests).
    #[must_use]
    pub fn with_sign_in_timing(mut self, poll: Duration, timeout: Duration) -> Self {
        self.sign_in_poll = poll;
        self.sign_in_timeout = timeout;
        self
    }

    fn busy_job_ports(&self, provider: ProviderId, cancel: CancelFlag) -> busy_job::BusyJobPorts {
        busy_job::BusyJobPorts {
            provider,
            cancel,
            providers_root: self.providers_root.clone(),
            setup: Arc::clone(&self.setup),
            secrets: Arc::clone(&self.secrets),
            settings: Arc::clone(&self.settings),
            bus: Arc::clone(&self.bus),
            installs: Arc::clone(&self.installs),
            last_problems: Arc::clone(&self.last_problems),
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
        if let Some(signing) = self.signing_in_overlay(provider) {
            return Ok(signing);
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
        // Healthy / in-flight states win. Sticky problems (failed install / sign-in) overlay
        // NotInstalled, Found, NeedsSignIn and Problem.
        if status.state == ProviderSetupState::Ready
            || status.state == ProviderSetupState::Installing
            || status.state == ProviderSetupState::SigningIn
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

#[derive(Debug, Default, Clone, Copy)]
struct UnconfiguredProviderAuth;

#[async_trait::async_trait]
impl ProviderAuth for UnconfiguredProviderAuth {
    async fn start_sign_in(
        &self,
        _provider: &ProviderId,
        _binary: &Path,
        _cancel: CancelFlag,
    ) -> AppResult<crate::ports::SignInStart> {
        Err(AppError::Validation(
            "provider sign-in is not configured".into(),
        ))
    }

    async fn sign_out_everywhere(&self, _provider: &ProviderId, _binary: &Path) -> AppResult<()> {
        Err(AppError::Validation(
            "provider sign-out everywhere is not configured".into(),
        ))
    }

    fn allows_sign_in_url(&self, _provider: &ProviderId, _url: &str) -> bool {
        false
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct NoopUrlOpener;

impl UrlOpener for NoopUrlOpener {
    fn open(&self, _url: &str) -> AppResult<()> {
        Ok(())
    }
}

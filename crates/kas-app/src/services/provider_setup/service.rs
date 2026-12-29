//! [`ProviderSetupService`] construction and status / binary / API-key commands.

use super::busy_job;
use super::classify;
use super::install::ActiveInstall;
use super::shared_probe::{ProviderChanges, SharedProbe};
use super::sign_in::SignInTiming;
use super::stubs::{NoopUrlOpener, UnconfiguredProviderAuth};
use crate::events::{AppEvent, EventBus};
use crate::ports::{
    AgentConnector, ArtifactFetcher, CancelFlag, InstallPlanner, ProviderAuth,
    ProviderAvailability, ProviderSetup, ProviderSetupState, ProviderSetupStatus, SecretStore,
    SettingsRepo, SetupProblem, UrlOpener,
};
use crate::services::lock;
use crate::services::secrets::off_worker;
use crate::{AppError, AppResult, provider_not_supported_yet};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a card waits for the adapter's download size before showing without it.
const ADAPTER_SIZE_WAIT: Duration = Duration::from_secs(5);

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
    pub(super) connector: Arc<dyn AgentConnector>,
    pub(super) setup: Arc<dyn ProviderSetup>,
    pub(super) secrets: Arc<dyn SecretStore>,
    pub(super) settings: Arc<dyn SettingsRepo>,
    pub(super) bus: Arc<dyn EventBus>,
    pub(super) planner: Arc<dyn InstallPlanner>,
    pub(super) fetcher: Arc<dyn ArtifactFetcher>,
    pub(super) providers_root: PathBuf,
    pub(super) auth: Arc<dyn ProviderAuth>,
    pub(super) opener: Arc<dyn UrlOpener>,
    pub(super) installs: Arc<Mutex<HashMap<String, ActiveInstall>>>,
    pub(super) last_problems: Arc<Mutex<HashMap<String, SetupProblem>>>,
    pub(super) sign_in_poll: Duration,
    pub(super) sign_in_timeout: Duration,
    pub(super) changes: Arc<ProviderChanges>,
    adapter_bytes: Mutex<Option<u64>>,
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
        let changes = Arc::new(ProviderChanges::default());
        let setup = Arc::new(SharedProbe::new(setup, Arc::clone(&changes)));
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
            changes,
            adapter_bytes: Mutex::new(None),
        }
    }

    /// Wires provider login / logout and the URL opener.
    #[must_use]
    pub fn with_auth(mut self, ports: super::ProviderAuthPorts) -> Self {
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

    pub(super) fn busy_job_ports(
        &self,
        provider: ProviderId,
        cancel: CancelFlag,
    ) -> busy_job::BusyJobPorts {
        busy_job::BusyJobPorts {
            provider,
            cancel,
            shared: busy_job::SharedJobPorts {
                providers_root: self.providers_root.clone(),
                setup: Arc::clone(&self.setup),
                secrets: Arc::clone(&self.secrets),
                settings: Arc::clone(&self.settings),
                bus: Arc::clone(&self.bus),
                installs: Arc::clone(&self.installs),
                last_problems: Arc::clone(&self.last_problems),
                changes: Arc::clone(&self.changes),
            },
        }
    }

    /// How many sign-ins, installs, key and binary changes `provider` has had since start.
    pub(crate) fn change_count(&self, provider: &ProviderId) -> u64 {
        self.changes.count(provider)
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
        self.changes.note(provider);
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
        let item = SecretKey::provider_api_key(provider);
        off_worker(&self.secrets, move |store| store.set(&item, key)).await?;
        self.changes.note(provider);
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
        let item = SecretKey::provider_api_key(provider);
        off_worker(&self.secrets, move |store| store.delete(&item)).await?;
        self.changes.note(provider);
        let status = self.assemble(provider, None).await?;
        self.publish(status.clone());
        Ok(status)
    }

    pub(super) async fn assemble(
        &self,
        provider: &ProviderId,
        probed_path: Option<PathBuf>,
    ) -> AppResult<ProviderSetupStatus> {
        let observed = match probed_path {
            Some(path) => self.setup.use_binary(provider, path).await?,
            None => self.setup.status(provider).await?,
        };
        let chosen = self.settings.provider_binary(provider).await?;
        let api_key = self
            .secrets
            .contains(&SecretKey::provider_api_key(provider));
        let mut status = classify::classify_setup(
            provider.clone(),
            &observed,
            chosen.as_deref(),
            api_key,
            &self.providers_root,
            self.setup.lacks_adapter(provider),
        );
        self.fill_adapter_size(provider, &mut status).await;
        Ok(status)
    }

    /// Reads the download size from the release once, so the card can say it first.
    async fn fill_adapter_size(&self, provider: &ProviderId, status: &mut ProviderSetupStatus) {
        let Some(download) = status.adapter_download.as_mut() else {
            return;
        };
        if let Some(bytes) = *lock(&self.adapter_bytes) {
            download.bytes = Some(bytes);
            return;
        }
        let plan = tokio::time::timeout(ADAPTER_SIZE_WAIT, self.planner.adapter(provider));
        download.bytes = plan
            .await
            .ok()
            .and_then(Result::ok)
            .and_then(|plan| plan.artifacts.iter().map(|artifact| artifact.size).sum());
        *lock(&self.adapter_bytes) = download.bytes;
    }

    pub(super) fn display_name(&self, provider: &ProviderId) -> String {
        self.connector
            .providers()
            .into_iter()
            .find(|info| &info.id == provider)
            .map_or_else(|| provider.to_string(), |info| info.display_name)
    }

    pub(super) fn ensure_available(&self, provider: &ProviderId) -> AppResult<()> {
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

    pub(super) fn publish(&self, status: ProviderSetupStatus) {
        self.bus.publish(AppEvent::ProviderStateChanged { status });
    }

    /// Updates the in-flight busy slot for `provider` when one exists.
    pub(super) fn update_busy_slot(
        &self,
        provider: &ProviderId,
        update: impl FnOnce(&mut ActiveInstall),
    ) {
        let mut installs = lock(&self.installs);
        if let Some(slot) = installs.get_mut(provider.as_str()) {
            update(slot);
        }
    }

    /// Stores the pre-busy snapshot on the in-flight slot.
    pub(super) fn remember_busy_previous(
        &self,
        provider: &ProviderId,
        previous: ProviderSetupStatus,
    ) {
        self.update_busy_slot(provider, |slot| {
            slot.previous = previous;
        });
    }

    pub(super) fn clear_last_problem(&self, provider: &ProviderId) {
        lock(&self.last_problems).remove(provider.as_str());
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
        // A program that is not there outranks an older failure: reinstalling is the way out.
        if status
            .problem
            .as_ref()
            .is_some_and(|problem| problem.fix.replaces_program())
        {
            return;
        }
        let problems = lock(&self.last_problems);
        if let Some(problem) = problems.get(provider.as_str()) {
            status.state = ProviderSetupState::Problem;
            status.problem = Some(problem.clone());
        }
    }
}

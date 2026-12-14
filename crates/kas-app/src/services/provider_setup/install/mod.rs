//! App-managed install / update / remove orchestration.

mod job;
mod paths;
mod reservation;

use super::ProviderSetupService;
use crate::ports::{InstallProgress, InstallStep, ProviderSetupState, ProviderSetupStatus};
use crate::{AppError, AppResult};
use job::InstallTask;
use kas_domain::ProviderId;
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) use paths::is_under_providers_root;
pub(crate) use reservation::{ActiveInstall, BusyKind, BusyReservation};

impl ProviderSetupService {
    /// Starts an app-managed install for `provider` and returns the Installing snapshot.
    ///
    /// # Errors
    /// Returns validation when an install is already running, or planner failures before start.
    pub async fn install(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.start_install(provider).await
    }

    /// Cancels an in-flight install. The background task restores the previous snapshot.
    ///
    /// # Errors
    /// Returns validation when nothing is installing.
    pub async fn cancel_install(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        // Kept async to match the other install commands on the wire.
        tokio::task::yield_now().await;
        self.ensure_available(provider)?;
        let previous = {
            let installs = self
                .installs
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(slot) = installs.get(provider.as_str()) else {
                return Err(AppError::Validation(format!(
                    "provider `{provider}` is not installing"
                )));
            };
            if slot.kind != BusyKind::Install {
                return Err(AppError::Validation(format!(
                    "provider `{provider}` is not installing"
                )));
            }
            slot.cancel.cancel();
            slot.previous.clone()
        };
        Ok(previous)
    }

    /// Installs the latest version, replacing any previous app-managed copy.
    ///
    /// # Errors
    /// Same as [`Self::install`].
    pub async fn update(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.start_install(provider).await
    }

    /// Deletes app-managed version directories for `provider` and clears the stored choice when it
    /// pointed inside that tree. Never touches paths outside the app-managed providers directory.
    ///
    /// # Errors
    /// Returns storage or filesystem failures.
    pub async fn remove(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        let placeholder = placeholder_status(provider);
        let (reservation, _cancel) =
            BusyReservation::try_begin(&self.installs, provider, BusyKind::Remove, placeholder)?;
        let provider_dir = self.provider_dir(provider);
        let chosen = self.settings.provider_binary(provider).await?;
        if let Some(path) = chosen.as_ref()
            && path.starts_with(&provider_dir)
        {
            self.settings.clear_provider_binary(provider).await?;
        }
        if provider_dir.exists() {
            tokio::fs::remove_dir_all(&provider_dir)
                .await
                .map_err(|source| {
                    AppError::Runtime(format!(
                        "remove app-managed provider dir {}: {source}",
                        provider_dir.display()
                    ))
                })?;
        }
        self.clear_last_problem(provider);
        let status = self.assemble(provider, None).await?;
        self.publish(status.clone());
        drop(reservation);
        Ok(status)
    }

    async fn start_install(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        let placeholder = placeholder_status(provider);
        let (reservation, cancel) =
            BusyReservation::try_begin(&self.installs, provider, BusyKind::Install, placeholder)?;
        let previous = self.assemble(provider, None).await?;
        if cancel.is_cancelled() {
            return Err(AppError::Validation("install cancelled".into()));
        }
        {
            let mut installs = self
                .installs
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(slot) = installs.get_mut(provider.as_str()) {
                slot.previous = previous.clone();
            }
        }
        let plan = self.planner.latest(provider).await?;
        if cancel.is_cancelled() {
            return Err(AppError::Validation("install cancelled".into()));
        }
        plan.validate()?;
        let version_dir = self.provider_dir(provider).join(&plan.version);
        let staging_dir = self
            .provider_dir(provider)
            .join(format!(".staging-{}", plan.version));
        if staging_dir.exists() {
            tokio::fs::remove_dir_all(&staging_dir)
                .await
                .map_err(|source| {
                    AppError::Runtime(format!(
                        "clear staging dir {}: {source}",
                        staging_dir.display()
                    ))
                })?;
        }
        tokio::fs::create_dir_all(&staging_dir)
            .await
            .map_err(|source| {
                AppError::Runtime(format!(
                    "create staging dir {}: {source}",
                    staging_dir.display()
                ))
            })?;
        if cancel.is_cancelled() {
            let _ = tokio::fs::remove_dir_all(&staging_dir).await;
            return Err(AppError::Validation("install cancelled".into()));
        }
        let installing = installing_status(provider, &previous);
        self.clear_last_problem(provider);
        self.publish(installing.clone());

        let task = InstallTask {
            provider: provider.clone(),
            plan,
            version_dir,
            staging_dir,
            cancel,
            providers_root: self.providers_root.clone(),
            fetcher: Arc::clone(&self.fetcher),
            setup: Arc::clone(&self.setup),
            secrets: Arc::clone(&self.secrets),
            settings: Arc::clone(&self.settings),
            bus: Arc::clone(&self.bus),
            installs: Arc::clone(&self.installs),
            last_problems: Arc::clone(&self.last_problems),
        };
        // Slot stays until the background job finishes.
        reservation.disarm();
        tokio::spawn(async move {
            task.run().await;
        });
        Ok(installing)
    }

    pub(super) fn provider_dir(&self, provider: &ProviderId) -> PathBuf {
        self.providers_root.join(provider.as_str())
    }

    pub(super) fn installing_overlay(&self, provider: &ProviderId) -> Option<ProviderSetupStatus> {
        let installs = self
            .installs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let slot = installs.get(provider.as_str())?;
        if slot.kind != BusyKind::Install {
            return None;
        }
        let mut status = installing_status(provider, &slot.previous);
        status.install.clone_from(&slot.progress);
        Some(status)
    }
}

fn placeholder_status(provider: &ProviderId) -> ProviderSetupStatus {
    ProviderSetupStatus {
        provider: provider.clone(),
        state: ProviderSetupState::NotInstalled,
        version: None,
        binary: None,
        found: Vec::new(),
        auth: None,
        account: None,
        problem: None,
        install: None,
        sign_in: None,
    }
}

fn installing_status(provider: &ProviderId, previous: &ProviderSetupStatus) -> ProviderSetupStatus {
    ProviderSetupStatus {
        provider: provider.clone(),
        state: ProviderSetupState::Installing,
        version: previous.version.clone(),
        binary: previous.binary.clone(),
        found: Vec::new(),
        auth: previous.auth,
        account: previous.account.clone(),
        problem: None,
        install: Some(InstallProgress {
            step: InstallStep::Download,
            done_bytes: 0,
            total_bytes: None,
        }),
        sign_in: None,
    }
}

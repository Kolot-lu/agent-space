//! App-managed install / update / remove orchestration.

mod job;
mod paths;
mod reservation;

use super::ProviderSetupService;
use super::status_overlay::{installing_status, placeholder_status};
use crate::ports::ProviderSetupStatus;
use crate::{AppError, AppResult};
use job::InstallTask;
use kas_domain::ProviderId;
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) use paths::is_under_providers_root;
pub(crate) use reservation::{
    ActiveInstall, BusyKind, BusyReservation, cancel_busy, with_busy_slot,
};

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
        cancel_busy(self.installs.as_ref(), provider, BusyKind::Install)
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
            ports: self.busy_job_ports(provider.clone(), cancel),
            plan,
            version_dir,
            staging_dir,
            fetcher: Arc::clone(&self.fetcher),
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

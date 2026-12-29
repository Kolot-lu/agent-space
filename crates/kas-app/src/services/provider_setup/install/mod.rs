//! App-managed install / update / remove orchestration.

mod adapter;
mod job;
mod latest;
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

pub use adapter::{ADAPTER_ONLY_DIR, download_adapter};
pub(crate) use paths::is_under_providers_root;
pub(crate) use reservation::{
    ActiveInstall, BusyKind, BusyReservation, cancel_busy, map_busy_slot, with_busy_slot,
};

impl ProviderSetupService {
    /// Starts an app-managed install for `provider` and returns the Installing snapshot.
    ///
    /// # Errors
    /// Returns validation when an install is already running, or planner failures before start.
    pub async fn install(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.start_install(provider, false).await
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

    /// Installs the latest version, replacing any previous app-managed copy. When that copy
    /// already is the latest release nothing is downloaded and the current snapshot comes
    /// back instead of [`crate::ports::ProviderSetupState::Installing`].
    ///
    /// # Errors
    /// Same as [`Self::install`].
    pub async fn update(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.start_install(provider, true).await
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
        let adapter_dir =
            (provider.as_str() == "claude").then(|| self.providers_root.join(ADAPTER_ONLY_DIR));
        for dir in std::iter::once(provider_dir).chain(adapter_dir) {
            if dir.exists() {
                tokio::fs::remove_dir_all(&dir).await.map_err(|source| {
                    AppError::Runtime(format!(
                        "remove app-managed provider dir {}: {source}",
                        dir.display()
                    ))
                })?;
            }
        }
        self.clear_last_problem(provider);
        let status = self.assemble(provider, None).await?;
        self.publish(status.clone());
        drop(reservation);
        Ok(status)
    }

    async fn start_install(
        &self,
        provider: &ProviderId,
        only_if_newer: bool,
    ) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        let placeholder = placeholder_status(provider);
        let (reservation, cancel) =
            BusyReservation::try_begin(&self.installs, provider, BusyKind::Install, placeholder)?;
        let previous = self.assemble(provider, None).await?;
        if cancel.is_cancelled() {
            return Err(AppError::Validation("install cancelled".into()));
        }
        self.remember_busy_previous(provider, previous.clone());
        // A CLI the user chose stays chosen: only what it lacks is downloaded.
        let adapter_only = previous.adapter_download.is_some()
            && self.settings.provider_binary(provider).await?.is_some();
        let plan = if adapter_only {
            self.planner.adapter(provider).await?
        } else {
            self.planner.latest(provider).await?
        };
        if cancel.is_cancelled() {
            return Err(AppError::Validation("install cancelled".into()));
        }
        plan.validate()?;
        if only_if_newer && !adapter_only && self.has_latest(provider, &plan).await {
            tracing::info!(%provider, version = %plan.version, "already the latest version");
            // The slot is released as the reservation goes out of scope.
            return Ok(previous);
        }
        let version_dir = self.provider_dir(provider).join(&plan.version);
        let staging_dir = self
            .provider_dir(provider)
            .join(format!(".staging-{}", plan.version));
        if !adapter_only && staging_dir.exists() {
            tokio::fs::remove_dir_all(&staging_dir)
                .await
                .map_err(|source| {
                    AppError::Runtime(format!(
                        "clear staging dir {}: {source}",
                        staging_dir.display()
                    ))
                })?;
        }
        if !adapter_only {
            tokio::fs::create_dir_all(&staging_dir)
                .await
                .map_err(|source| {
                    AppError::Runtime(format!(
                        "create staging dir {}: {source}",
                        staging_dir.display()
                    ))
                })?;
        }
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
            adapter_only,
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
        map_busy_slot(
            self.installs.as_ref(),
            provider,
            BusyKind::Install,
            |slot| {
                let mut status = installing_status(provider, &slot.previous);
                status.install.clone_from(&slot.progress);
                status
            },
        )
    }
}

//! Background install job: fetch into staging, promote, clean up.

use super::latest::{DOWNLOADS_NOTE, downloads_note};
use super::{ADAPTER_ONLY_DIR, ActiveInstall, download_adapter};
use crate::events::AppEvent;
use crate::ports::{
    ArtifactFetcher, BinarySource, InstallPlan, InstallProgress, ProviderSetupState,
    ProviderSetupStatus, SetupFix,
};
use crate::services::lock;
use crate::services::provider_setup::busy_job::BusyJobPorts;
use crate::services::provider_setup::classify::classify_setup;
use kas_domain::{ProviderId, SecretKey};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(super) struct InstallTask {
    pub(super) ports: BusyJobPorts,
    pub(super) plan: InstallPlan,
    pub(super) version_dir: PathBuf,
    pub(super) staging_dir: PathBuf,
    pub(super) fetcher: Arc<dyn ArtifactFetcher>,
    /// Downloads the adapter alone and leaves the chosen CLI as it is.
    pub(super) adapter_only: bool,
}

impl InstallTask {
    pub(super) async fn run(self) {
        match self.execute().await {
            Ok(status) => self.ports.finish_ok(status),
            Err(InstallFailure::Cancelled) => self.finish_cancelled(),
            Err(InstallFailure::Failed(message)) => self.finish_failed(message),
        }
    }

    async fn execute(&self) -> Result<ProviderSetupStatus, InstallFailure> {
        if self.adapter_only {
            return self.execute_adapter_only().await;
        }
        for artifact in &self.plan.artifacts {
            if self.ports.cancel.is_cancelled() {
                return Err(InstallFailure::Cancelled);
            }
            let on_progress = self.progress_sink();
            self.fetcher
                .fetch(
                    artifact,
                    &self.staging_dir,
                    &on_progress,
                    &self.ports.cancel,
                )
                .await
                .map_err(|err| self.failure(&err))?;
        }
        if self.ports.cancel.is_cancelled() {
            return Err(InstallFailure::Cancelled);
        }
        // A download that lacks the file to launch must not replace a working install.
        if !self.staging_dir.join(&self.plan.entry).is_file() {
            return Err(InstallFailure::Failed(format!(
                "the download has no file {}",
                self.version_dir.join(&self.plan.entry).display()
            )));
        }
        tokio::fs::write(
            self.staging_dir.join(DOWNLOADS_NOTE),
            downloads_note(&self.plan),
        )
        .await
        .map_err(|source| InstallFailure::Failed(format!("note the downloads: {source}")))?;
        self.promote_staging().await?;
        let entry = self.version_dir.join(&self.plan.entry);
        self.ports
            .shared
            .settings
            .save_provider_binary(&self.ports.provider, &entry)
            .await
            .map_err(|err| InstallFailure::Failed(err.to_string()))?;
        self.delete_other_versions().await?;
        // This install brought its own adapter, which a copy downloaded earlier would hide.
        if self.ports.provider.as_str() == "claude" {
            let dir = self.ports.shared.providers_root.join(ADAPTER_ONLY_DIR);
            let _ = tokio::fs::remove_dir_all(dir).await;
        }
        let observed = self
            .ports
            .shared
            .setup
            .use_binary(&self.ports.provider, entry.clone())
            .await
            .map_err(|err| InstallFailure::Failed(err.to_string()))?;
        let mut status = self.classify(&observed, Some(entry.as_path()));
        status.binary = Some((entry, BinarySource::AppManaged));
        Ok(status)
    }

    async fn execute_adapter_only(&self) -> Result<ProviderSetupStatus, InstallFailure> {
        download_adapter(
            &self.plan,
            self.fetcher.as_ref(),
            &self.ports.shared.providers_root,
            &self.progress_sink(),
            &self.ports.cancel,
        )
        .await
        .map_err(|err| self.failure(&err))?;
        let provider = &self.ports.provider;
        let shared = &self.ports.shared;
        // A probe shared with callers from before the download would still miss the adapter.
        shared.changes.note(provider);
        let observed = shared
            .setup
            .status(provider)
            .await
            .map_err(|err| self.failure(&err))?;
        let chosen = shared
            .settings
            .provider_binary(provider)
            .await
            .map_err(|err| self.failure(&err))?;
        Ok(self.classify(&observed, chosen.as_deref()))
    }

    fn progress_sink(&self) -> impl Fn(InstallProgress) + Send + Sync + use<> {
        let installs = Arc::clone(&self.ports.shared.installs);
        let bus = Arc::clone(&self.ports.shared.bus);
        let provider = self.ports.provider.clone();
        move |progress| emit_progress(&installs, &bus, &provider, progress)
    }

    fn classify(
        &self,
        observed: &ProviderSetupStatus,
        chosen: Option<&Path>,
    ) -> ProviderSetupStatus {
        let provider = &self.ports.provider;
        let api_key = self
            .ports
            .shared
            .secrets
            .contains(&SecretKey::provider_api_key(provider));
        classify_setup(
            provider.clone(),
            observed,
            chosen,
            api_key,
            &self.ports.shared.providers_root,
            self.ports.shared.setup.lacks_adapter(provider),
        )
    }

    fn failure(&self, err: &crate::AppError) -> InstallFailure {
        if self.ports.cancel.is_cancelled() {
            InstallFailure::Cancelled
        } else {
            InstallFailure::Failed(err.to_string())
        }
    }

    async fn promote_staging(&self) -> Result<(), InstallFailure> {
        if self.version_dir.exists() {
            tokio::fs::remove_dir_all(&self.version_dir)
                .await
                .map_err(|source| {
                    InstallFailure::Failed(format!(
                        "replace version dir {}: {source}",
                        self.version_dir.display()
                    ))
                })?;
        }
        if let Some(parent) = self.version_dir.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|source| {
                InstallFailure::Failed(format!(
                    "create provider dir {}: {source}",
                    parent.display()
                ))
            })?;
        }
        tokio::fs::rename(&self.staging_dir, &self.version_dir)
            .await
            .map_err(|source| {
                InstallFailure::Failed(format!(
                    "promote staging {} → {}: {source}",
                    self.staging_dir.display(),
                    self.version_dir.display()
                ))
            })?;
        Ok(())
    }

    async fn delete_other_versions(&self) -> Result<(), InstallFailure> {
        let provider_dir = self
            .ports
            .shared
            .providers_root
            .join(self.ports.provider.as_str());
        let mut entries = tokio::fs::read_dir(&provider_dir).await.map_err(|source| {
            InstallFailure::Failed(format!(
                "list provider dir {}: {source}",
                provider_dir.display()
            ))
        })?;
        while let Some(entry) = entries.next_entry().await.map_err(|source| {
            InstallFailure::Failed(format!(
                "read provider dir {}: {source}",
                provider_dir.display()
            ))
        })? {
            let path = entry.path();
            if path == self.version_dir {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') {
                let _ = tokio::fs::remove_dir_all(&path).await;
                continue;
            }
            let is_dir = entry
                .file_type()
                .await
                .is_ok_and(|file_type| file_type.is_dir());
            if is_dir {
                tokio::fs::remove_dir_all(&path).await.map_err(|source| {
                    InstallFailure::Failed(format!(
                        "remove old version {}: {source}",
                        path.display()
                    ))
                })?;
            }
        }
        Ok(())
    }

    fn finish_cancelled(&self) {
        let previous = self.ports.take_previous();
        let _ = std::fs::remove_dir_all(&self.staging_dir);
        if let Some(status) = previous {
            self.ports.publish_restored(status);
        }
    }

    fn finish_failed(&self, message: String) {
        let previous = self.ports.take_previous();
        let _ = std::fs::remove_dir_all(&self.staging_dir);
        let status = previous.unwrap_or_else(|| {
            ProviderSetupStatus::empty(self.ports.provider.clone(), ProviderSetupState::Problem)
        });
        self.ports
            .finish_problem(status, message, SetupFix::InstallFailed);
    }
}

enum InstallFailure {
    Cancelled,
    Failed(String),
}

fn emit_progress(
    installs: &std::sync::Mutex<std::collections::HashMap<String, ActiveInstall>>,
    bus: &Arc<dyn crate::events::EventBus>,
    provider: &ProviderId,
    progress: InstallProgress,
) {
    let should_emit = {
        let mut installs = lock(installs);
        let Some(slot) = installs.get_mut(provider.as_str()) else {
            return;
        };
        slot.progress = Some(progress.clone());
        let now = Instant::now();
        let emit = slot
            .last_progress_emit
            .is_none_or(|at| now.duration_since(at) >= Duration::from_millis(100));
        if emit {
            slot.last_progress_emit = Some(now);
        }
        emit
    };
    if should_emit {
        bus.publish(AppEvent::ProviderInstallProgress {
            provider: provider.clone(),
            progress,
        });
    }
}

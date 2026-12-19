//! Background install job: fetch into staging, promote, clean up.

use super::ActiveInstall;
use crate::events::AppEvent;
use crate::ports::{
    ArtifactFetcher, BinarySource, InstallPlan, InstallProgress, ProviderSetupState,
    ProviderSetupStatus,
};
use crate::services::provider_setup::busy_job::BusyJobPorts;
use kas_domain::{ProviderId, SecretKey};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(super) struct InstallTask {
    pub(super) ports: BusyJobPorts,
    pub(super) plan: InstallPlan,
    pub(super) version_dir: PathBuf,
    pub(super) staging_dir: PathBuf,
    pub(super) fetcher: Arc<dyn ArtifactFetcher>,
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
        for artifact in &self.plan.artifacts {
            if self.ports.cancel.is_cancelled() {
                return Err(InstallFailure::Cancelled);
            }
            let installs = Arc::clone(&self.ports.shared.installs);
            let bus = Arc::clone(&self.ports.shared.bus);
            let provider = self.ports.provider.clone();
            let on_progress = move |progress: InstallProgress| {
                emit_progress(&installs, &bus, &provider, progress);
            };
            self.fetcher
                .fetch(
                    artifact,
                    &self.staging_dir,
                    &on_progress,
                    &self.ports.cancel,
                )
                .await
                .map_err(|err| {
                    if self.ports.cancel.is_cancelled() {
                        InstallFailure::Cancelled
                    } else {
                        InstallFailure::Failed(err.to_string())
                    }
                })?;
        }
        if self.ports.cancel.is_cancelled() {
            return Err(InstallFailure::Cancelled);
        }
        self.promote_staging().await?;
        let entry = self.version_dir.join(&self.plan.entry);
        self.ports
            .shared
            .settings
            .save_provider_binary(&self.ports.provider, &entry)
            .await
            .map_err(|err| InstallFailure::Failed(err.to_string()))?;
        self.delete_other_versions().await?;
        let observed = self
            .ports
            .shared
            .setup
            .use_binary(&self.ports.provider, entry.clone())
            .await
            .map_err(|err| InstallFailure::Failed(err.to_string()))?;
        let has_api_key = self
            .ports
            .shared
            .secrets
            .get(&SecretKey::provider_api_key(&self.ports.provider))
            .map_err(|err| InstallFailure::Failed(err.to_string()))?
            .is_some();
        let mut status = super::super::classify::classify_setup(
            self.ports.provider.clone(),
            &observed,
            Some(entry.as_path()),
            has_api_key,
            &self.ports.shared.providers_root,
        );
        status.binary = Some((entry, BinarySource::AppManaged));
        Ok(status)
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
        let status = previous.unwrap_or_else(|| ProviderSetupStatus {
            provider: self.ports.provider.clone(),
            state: ProviderSetupState::Problem,
            version: None,
            binary: None,
            found: Vec::new(),
            auth: None,
            account: None,
            problem: None,
            install: None,
            sign_in: None,
        });
        self.ports.finish_problem(status, message);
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
        let mut installs = installs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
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

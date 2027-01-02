//! Executable swap, rollback, cleanup and restart over the runtime helpers.

use super::bundle::{BUNDLED_REASON, is_bundled};
use super::options::{FROM_SOURCE, UpdateOptions};
use kas_app::{AppError, AppResult, CannotInstall, InstallRefusal, StagedUpdate, UpdateInstaller};
use kas_runtime::update::{Os, can_install, cleanup_after_start, rollback, staged_path, swap};
use kas_server::ShutdownHandle;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set by the installer when the daemon should restart itself once it has stopped serving.
#[derive(Debug, Default)]
pub struct RestartRequest(AtomicBool);

impl RestartRequest {
    /// Whether an update asked for a restart.
    #[must_use]
    pub fn is_requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    pub(crate) fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Installs a staged binary over the running executable.
pub struct ExeInstaller {
    exe: PathBuf,
    os: Os,
    version: String,
    refusal: Option<(CannotInstall, &'static str)>,
    has_key: bool,
    data_dir: PathBuf,
    shutdown: ShutdownHandle,
    restart: Arc<RestartRequest>,
}

impl ExeInstaller {
    /// An installer for the executable `exe`.
    #[must_use]
    pub fn new(
        options: &UpdateOptions,
        exe: PathBuf,
        data_dir: PathBuf,
        shutdown: ShutdownHandle,
        restart: Arc<RestartRequest>,
    ) -> Self {
        Self {
            os: Os::from_triple(&options.triple),
            version: options.version.clone(),
            refusal: options.refusal,
            has_key: options
                .keys
                .iter()
                .any(|key| key.iter().any(|byte| *byte != 0)),
            exe,
            data_dir,
            shutdown,
            restart,
        }
    }
}

fn failed(err: impl std::fmt::Display) -> AppError {
    AppError::Runtime(err.to_string())
}

async fn blocking(
    work: impl FnOnce() -> Result<(), kas_runtime::RuntimeError> + Send + 'static,
) -> AppResult<()> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(failed)?
        .map_err(failed)
}

#[async_trait::async_trait]
impl UpdateInstaller for ExeInstaller {
    fn can_install(&self) -> Result<(), InstallRefusal> {
        if let Some((kind, reason)) = self.refusal {
            return Err(InstallRefusal::new(kind, reason));
        }
        if self.version == "0.0.0" {
            return Err(InstallRefusal::new(CannotInstall::DevBuild, FROM_SOURCE));
        }
        if !self.has_key {
            return Err(InstallRefusal::new(
                CannotInstall::Other,
                "this build has no update key",
            ));
        }
        if is_bundled(&self.exe, Path::exists) {
            return Err(InstallRefusal::new(CannotInstall::Other, BUNDLED_REASON));
        }
        can_install(&self.exe)
            .map_err(|reason| InstallRefusal::new(CannotInstall::ReadOnly, reason))
    }

    async fn swap(&self, staged: &StagedUpdate) -> AppResult<()> {
        let expected = staged_path(&self.exe, self.os);
        if staged.path != expected {
            return Err(AppError::Runtime(
                "the staged update is not next to the running executable".to_owned(),
            ));
        }
        let (exe, os) = (self.exe.clone(), self.os);
        blocking(move || swap(&exe, os)).await
    }

    async fn rollback(&self) -> AppResult<()> {
        let (exe, os) = (self.exe.clone(), self.os);
        blocking(move || rollback(&exe, os)).await
    }

    async fn cleanup(&self) -> AppResult<()> {
        let _ = tokio::fs::remove_dir_all(self.data_dir.join("updates")).await;
        let _ = tokio::fs::remove_file(staged_path(&self.exe, self.os)).await;
        cleanup_after_start(&self.exe);
        Ok(())
    }

    async fn restart(&self) -> AppResult<()> {
        self.restart.request();
        self.shutdown.request();
        Ok(())
    }
}

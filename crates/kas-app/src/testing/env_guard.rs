//! Recording [`EnvGuardFiles`] fake.

use crate::ports::{EnvDenyStyle, EnvGuardFiles, EnvGuardOutcome};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Records [`EnvGuardFiles::apply`] calls for launch tests.
#[derive(Default)]
pub struct FakeEnvGuardFiles {
    calls: Mutex<Vec<(PathBuf, EnvDenyStyle)>>,
    fail: AtomicBool,
}

impl FakeEnvGuardFiles {
    /// Empty recorder that succeeds.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes later [`EnvGuardFiles::apply`] calls fail.
    pub fn fail_apply(&self) {
        self.fail.store(true, Ordering::SeqCst);
    }

    /// Recorded `(worktree, style)` pairs, oldest first.
    #[must_use]
    pub fn calls(&self) -> Vec<(PathBuf, EnvDenyStyle)> {
        lock(&self.calls).clone()
    }
}

#[async_trait::async_trait]
impl EnvGuardFiles for FakeEnvGuardFiles {
    async fn apply(&self, worktree: &Path, style: EnvDenyStyle) -> AppResult<EnvGuardOutcome> {
        lock(&self.calls).push((worktree.to_path_buf(), style));
        if self.fail.load(Ordering::SeqCst) {
            return Err(AppError::Runtime("env guard apply failed".into()));
        }
        Ok(EnvGuardOutcome::Written)
    }
}

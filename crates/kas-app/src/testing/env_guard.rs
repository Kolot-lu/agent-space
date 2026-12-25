//! Recording [`EnvGuardFiles`] fake.

use crate::ports::{EnvDenyStyle, EnvGuardFiles, EnvGuardOutcome};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// One recorded call: worktree, style and protected roots.
pub type EnvGuardCall = (PathBuf, EnvDenyStyle, Vec<PathBuf>);

/// Records [`EnvGuardFiles::apply`] calls for launch tests.
#[derive(Default)]
pub struct FakeEnvGuardFiles {
    calls: Mutex<Vec<EnvGuardCall>>,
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

    /// Recorded calls, oldest first.
    #[must_use]
    pub fn calls(&self) -> Vec<EnvGuardCall> {
        lock(&self.calls).clone()
    }
}

#[async_trait::async_trait]
impl EnvGuardFiles for FakeEnvGuardFiles {
    async fn apply(
        &self,
        worktree: &Path,
        style: EnvDenyStyle,
        protected_roots: &[PathBuf],
    ) -> AppResult<EnvGuardOutcome> {
        lock(&self.calls).push((worktree.to_path_buf(), style, protected_roots.to_vec()));
        if self.fail.load(Ordering::SeqCst) {
            return Err(AppError::Runtime("env guard apply failed".into()));
        }
        Ok(EnvGuardOutcome::Written)
    }
}

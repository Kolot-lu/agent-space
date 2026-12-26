//! In-memory [`GitSetupPort`] fake.

use crate::AppResult;
use crate::ports::{GitInstall, GitSetup, GitSetupPort, validate_identity};
use crate::testing::util::lock;
use std::sync::Mutex;

/// Git setup that lives in memory: not installed until [`GitSetupPort::install`] runs.
pub struct FakeGitSetup {
    state: Mutex<GitSetup>,
}

impl FakeGitSetup {
    /// Git is missing; the install route is the macOS installer.
    #[must_use]
    pub fn missing() -> Self {
        Self::with(GitSetup {
            installed: false,
            version: None,
            name: None,
            email: None,
            install: GitInstall::Installer,
        })
    }

    /// Starts from `setup`.
    #[must_use]
    pub fn with(setup: GitSetup) -> Self {
        Self {
            state: Mutex::new(setup),
        }
    }

    fn snapshot(&self) -> GitSetup {
        lock(&self.state).clone()
    }
}

#[async_trait::async_trait]
impl GitSetupPort for FakeGitSetup {
    async fn read(&self) -> AppResult<GitSetup> {
        Ok(self.snapshot())
    }

    async fn install(&self) -> AppResult<GitSetup> {
        {
            let mut state = lock(&self.state);
            state.installed = true;
            state.version = Some("2.45.0".to_owned());
        }
        Ok(self.snapshot())
    }

    async fn set_identity(&self, name: &str, email: &str) -> AppResult<GitSetup> {
        let (name, email) = validate_identity(name, email)?;
        {
            let mut state = lock(&self.state);
            state.name = Some(name);
            state.email = Some(email);
        }
        Ok(self.snapshot())
    }
}

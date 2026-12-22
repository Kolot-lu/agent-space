//! Recording [`RepoCloner`] fake.

use crate::ports::RepoCloner;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Cloner that records its calls and optionally fails with a scripted git error.
#[derive(Default)]
pub struct FakeRepoCloner {
    calls: Mutex<Vec<(String, PathBuf)>>,
    failure: Mutex<Option<String>>,
}

impl FakeRepoCloner {
    /// Creates a cloner that succeeds.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every following clone fail with `message`.
    pub fn fail_with(&self, message: &str) {
        *lock(&self.failure) = Some(message.to_owned());
    }

    /// `(url, into)` of every clone attempted so far.
    #[must_use]
    pub fn calls(&self) -> Vec<(String, PathBuf)> {
        lock(&self.calls).clone()
    }
}

#[async_trait::async_trait]
impl RepoCloner for FakeRepoCloner {
    async fn clone_repo(&self, url: &str, into: &Path) -> AppResult<()> {
        lock(&self.calls).push((url.to_owned(), into.to_path_buf()));
        match lock(&self.failure).clone() {
            Some(message) => Err(AppError::Validation(message)),
            None => Ok(()),
        }
    }
}

//! Git reads used to refresh the code map.

use crate::AppResult;
use kas_domain::BlobHash;
use std::path::Path;

/// Tracked files, blob contents and tree hashes from a git checkout.
#[async_trait::async_trait]
pub trait RepoFiles: Send + Sync {
    /// Tracked files as `(path, blob)` (`git ls-files -s`).
    ///
    /// # Errors
    /// Returns git failures as [`crate::AppError::Runtime`].
    async fn tracked(&self, root: &Path) -> AppResult<Vec<(String, BlobHash)>>;

    /// File contents, or `None` when binary, missing or larger than `max_bytes`.
    ///
    /// # Errors
    /// Returns git or I/O failures as [`crate::AppError::Runtime`].
    async fn read(&self, root: &Path, path: &str, max_bytes: u64) -> AppResult<Option<String>>;

    /// HEAD tree hash of `dir`, or `None` when the path is missing.
    ///
    /// # Errors
    /// Returns git failures as [`crate::AppError::Runtime`].
    async fn tree_hash(&self, root: &Path, dir: &str) -> AppResult<Option<String>>;

    /// Subjects of the latest `limit` commits on HEAD, newest first (`git log --format=%s`).
    /// The default is empty, for fakes that have no history.
    ///
    /// # Errors
    /// Returns git failures as [`crate::AppError::Runtime`].
    async fn log_subjects(&self, _root: &Path, _limit: usize) -> AppResult<Vec<String>> {
        Ok(Vec::new())
    }
}

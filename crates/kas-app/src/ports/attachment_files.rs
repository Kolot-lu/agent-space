//! On-disk (or fake) storage for attachment file bytes.

use crate::AppResult;
use kas_domain::ProjectId;
use std::path::{Path, PathBuf};

/// Result of storing attachment bytes: content hash and size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFile {
    /// Lowercase hex SHA-256 of the stored bytes.
    pub sha256: String,
    /// Size in bytes.
    pub size: u64,
}

/// Reads and writes attachment files under the app data directory.
#[async_trait::async_trait]
pub trait AttachmentFiles: Send + Sync {
    /// Writes `bytes` for `project` under `name`, hashing the content.
    ///
    /// An existing directory for the same hash is reused (dedupe).
    ///
    /// # Errors
    /// Returns validation failures for a bad `name`, or runtime/storage failures.
    async fn store_bytes(
        &self,
        project: ProjectId,
        name: &str,
        bytes: &[u8],
    ) -> AppResult<StoredFile>;

    /// Copies `source` into the project's attachment store, hashing while streaming.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when `source` is missing, validation
    /// failures for directories or bad names, or runtime failures.
    async fn store_copy(&self, project: ProjectId, source: &Path) -> AppResult<StoredFile>;

    /// Reads a previously stored file.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the file is missing, validation
    /// failures for a bad `name`, or runtime failures.
    async fn read(&self, project: ProjectId, sha256: &str, name: &str) -> AppResult<Vec<u8>>;

    /// Absolute (or fake) path of a stored file. Does not check that the file exists.
    fn path(&self, project: ProjectId, sha256: &str, name: &str) -> PathBuf;
}

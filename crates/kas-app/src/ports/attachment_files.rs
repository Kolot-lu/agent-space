//! On-disk (or fake) storage for attachment file bytes.

use crate::AppResult;
use kas_domain::{AttachmentId, ProjectId};
use std::path::{Path, PathBuf};

/// Result of storing attachment bytes: content hash and size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFile {
    /// Lowercase hex SHA-256 of the stored bytes.
    pub sha256: String,
    /// Size in bytes.
    pub size: u64,
}

/// Counts from copying an unpacked attachment into a repo folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopySummary {
    /// Regular files written.
    pub files: u32,
    /// Bytes written for regular files.
    pub bytes: u64,
}

/// Counts from unpacking one stored archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackSummary {
    /// Regular files written.
    pub files: u32,
    /// Directories created.
    pub dirs: u32,
    /// Bytes written for regular files.
    pub bytes: u64,
    /// Skipped entries as `"<path> (<reason>)"`.
    pub skipped: Vec<String>,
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

    /// Directory an attachment is unpacked into (`<attachments dir>/unpacked/<attachment id>`).
    ///
    /// Does not perform I/O.
    fn unpack_dir(&self, project: ProjectId, attachment: AttachmentId) -> PathBuf;

    /// Whether [`Self::unpack_dir`] already exists for this attachment.
    fn is_unpacked(&self, project: ProjectId, attachment: AttachmentId) -> bool;

    /// Unpacks a stored archive into [`Self::unpack_dir`].
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] `"Not an archive (zip, tar or tar.gz)"` when the file
    /// is not an archive; `"Archive refused: …"` for path escape, size, file count,
    /// compression ratio or corruption; a retry message if unpack is already running;
    /// [`crate::AppError::Runtime`] for I/O failures.
    async fn unpack(
        &self,
        project: ProjectId,
        sha256: &str,
        name: &str,
        attachment: AttachmentId,
    ) -> AppResult<UnpackSummary>;

    /// Copies the unpacked tree of `attachment` into `repo_root`/`target`.
    ///
    /// Copies regular files and directories only and refuses any symlink.
    /// When `overwrite` is false and the target already exists, returns
    /// [`crate::AppError::Validation`] `"Target folder already exists"`.
    ///
    /// # Errors
    /// Validation when the source is missing, a symlink is found, the target
    /// path goes through a link, a `.git` entry is present, or the target
    /// exists without overwrite; runtime failures for I/O.
    async fn copy_unpacked(
        &self,
        project: ProjectId,
        attachment: AttachmentId,
        repo_root: &Path,
        target: &Path,
        overwrite: bool,
    ) -> AppResult<CopySummary>;

    /// Whether `repo_root`/`target` already exists on disk (or in the fake).
    fn target_exists(&self, repo_root: &Path, target: &Path) -> bool;
}

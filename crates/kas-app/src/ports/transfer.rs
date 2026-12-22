//! Ports for chunked file transfer: part files on disk and the upload bookkeeping rows.

use crate::AppResult;
use kas_domain::{ProjectId, UploadId};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

/// One unfinished upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadRecord {
    /// Upload id (also the part file name).
    pub id: UploadId,
    /// Project the file will belong to.
    pub project: ProjectId,
    /// Declared file name.
    pub name: String,
    /// Media type, already resolved.
    pub mime: String,
    /// Declared total size in bytes.
    pub size: u64,
    /// Declared lowercase hex SHA-256 of the whole file.
    pub sha256: String,
    /// Bytes persisted so far.
    pub received: u64,
    /// Last time bytes arrived or the upload was resumed.
    pub updated_at: OffsetDateTime,
}

/// Persistence for unfinished uploads.
#[async_trait::async_trait]
pub trait UploadRepo: Send + Sync {
    /// Inserts or replaces an upload row by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, upload: &UploadRecord) -> AppResult<()>;

    /// Loads an upload; a missing id yields `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: UploadId) -> AppResult<Option<UploadRecord>>;

    /// The oldest unfinished upload of `project` with this hash and size, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn find_open(
        &self,
        project: ProjectId,
        sha256: &str,
        size: u64,
    ) -> AppResult<Option<UploadRecord>>;

    /// Stores the persisted byte count and touch time; an unknown id is a no-op.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn set_received(
        &self,
        id: UploadId,
        received: u64,
        updated_at: OffsetDateTime,
    ) -> AppResult<()>;

    /// Deletes an upload row; an unknown id is a no-op.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn delete(&self, id: UploadId) -> AppResult<()>;

    /// Uploads last touched strictly before `older_than`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn stale(&self, older_than: OffsetDateTime) -> AppResult<Vec<UploadRecord>>;
}

/// A path inside a project root, resolved and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPath {
    /// Canonical absolute path.
    pub path: PathBuf,
    /// Whether it is a directory.
    pub is_dir: bool,
}

/// Result of zipping a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipSummary {
    /// Regular files added.
    pub files: u32,
    /// Symlinks skipped.
    pub skipped_links: u32,
}

/// Part files and ranged reads for chunked transfer. Only runtime implements it for real.
#[async_trait::async_trait]
pub trait TransferFiles: Send + Sync {
    /// Path of the part file called `name` for `project`. Does not touch the disk.
    fn part_path(&self, project: ProjectId, name: &str) -> PathBuf;

    /// Length of the part file, or 0 when it does not exist.
    ///
    /// # Errors
    /// Returns runtime failures other than "missing".
    async fn part_len(&self, project: ProjectId, name: &str) -> AppResult<u64>;

    /// Cuts the part to `received` bytes, then appends `data`.
    ///
    /// # Errors
    /// [`crate::AppError::Conflict`] when the part is shorter than `received`;
    /// runtime failures otherwise.
    async fn append_part(
        &self,
        project: ProjectId,
        name: &str,
        received: u64,
        data: &[u8],
    ) -> AppResult<()>;

    /// Streams `path` through SHA-256 and returns the hash and size.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when missing; runtime failures otherwise.
    async fn hash_file(&self, path: &Path) -> AppResult<crate::ports::StoredFile>;

    /// Moves the part to `dest` by rename. When `dest` already exists the part is deleted.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the part is missing; runtime failures otherwise.
    async fn commit_part(&self, project: ProjectId, name: &str, dest: &Path) -> AppResult<()>;

    /// Deletes the part file; a missing file is fine.
    ///
    /// # Errors
    /// Returns runtime failures other than "missing".
    async fn delete_part(&self, project: ProjectId, name: &str) -> AppResult<()>;

    /// Reads at most `max` bytes of `path` starting at `offset`; short at the end of the file.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when missing; runtime failures otherwise.
    async fn read_range(&self, path: &Path, offset: u64, max: usize) -> AppResult<Vec<u8>>;

    /// Resolves `relative` under `root`, following links.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] `"Path is outside the project"` when it escapes;
    /// [`crate::AppError::NotFound`] when missing.
    async fn resolve_in_root(&self, root: &Path, relative: &str) -> AppResult<ResolvedPath>;

    /// Zips `dir` into the part `name` (files and folders; symlinks skipped).
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] when the result would pass `limit` bytes; runtime failures.
    async fn zip_dir(
        &self,
        project: ProjectId,
        name: &str,
        dir: &Path,
        limit: u64,
    ) -> AppResult<ZipSummary>;

    /// Deletes zip parts older than `max_age` in every project; returns how many.
    ///
    /// # Errors
    /// Returns runtime failures.
    async fn sweep_zips(&self, max_age: std::time::Duration) -> AppResult<u32>;
}

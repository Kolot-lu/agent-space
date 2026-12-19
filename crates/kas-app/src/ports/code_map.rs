//! Persistence for derived code-map files and ranked symbols.

use crate::AppResult;
use kas_domain::{BlobHash, FileIndex, ProjectId, RepoId, Symbol};

/// Persistence for indexed files and ranked symbols of a project.
#[async_trait::async_trait]
pub trait CodeMapRepo: Send + Sync {
    /// Blob hashes of indexed files for `(project, repo)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn file_blobs(
        &self,
        project: ProjectId,
        repo: RepoId,
    ) -> AppResult<Vec<(String, BlobHash)>>;

    /// Upserts one indexed file and its symbols.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_file(&self, project: ProjectId, repo: RepoId, file: &FileIndex) -> AppResult<()>;

    /// Removes indexed files and their symbols.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn remove_files(
        &self,
        project: ProjectId,
        repo: RepoId,
        paths: &[String],
    ) -> AppResult<()>;

    /// All indexed files of `project` (every repo).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn files(&self, project: ProjectId) -> AppResult<Vec<FileIndex>>;

    /// Writes ranks keyed by `(path, qualified)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn set_ranks(&self, project: ProjectId, ranks: &[(String, String, f64)])
    -> AppResult<()>;

    /// Symbols ordered by rank descending, then path, then start line.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn symbols(
        &self,
        project: ProjectId,
        path_prefix: Option<&str>,
        limit: usize,
    ) -> AppResult<Vec<Symbol>>;
}

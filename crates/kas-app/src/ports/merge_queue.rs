//! Persistence for merge-queue entries.

use crate::AppResult;
use kas_domain::{MergeEntry, MergeEntryId, ProjectId};
use time::OffsetDateTime;

/// Persistence for [`MergeEntry`] rows.
#[async_trait::async_trait]
pub trait MergeQueueRepo: Send + Sync {
    /// Inserts a new entry.
    ///
    /// # Errors
    /// [`crate::AppError::AlreadyExists`] when the id is taken, or storage failures.
    async fn insert(&self, entry: &MergeEntry) -> AppResult<()>;

    /// Replaces an existing entry.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the id is missing, or storage failures.
    async fn update(&self, entry: &MergeEntry) -> AppResult<()>;

    /// Loads one entry; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: MergeEntryId) -> AppResult<Option<MergeEntry>>;

    /// Lists a project's entries ordered by `queued_at`, then id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_project(&self, project: ProjectId) -> AppResult<Vec<MergeEntry>>;

    /// Lists entries that are not finished (active or blocked), oldest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_active(&self) -> AppResult<Vec<MergeEntry>>;

    /// Deletes finished entries whose `updated_at` is strictly before `cutoff`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn delete_finished_before(&self, cutoff: OffsetDateTime) -> AppResult<u32>;
}

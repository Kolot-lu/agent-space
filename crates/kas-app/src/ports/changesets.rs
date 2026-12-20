//! Persistence for settings changesets.

use crate::AppResult;
use kas_domain::{Changeset, ChangesetId, ProjectId};

/// Persistence for [`Changeset`]s.
#[async_trait::async_trait]
pub trait ChangesetRepo: Send + Sync {
    /// Upserts a changeset by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, changeset: &Changeset) -> AppResult<()>;

    /// Loads a changeset by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: ChangesetId) -> AppResult<Option<Changeset>>;

    /// Newest `limit` changesets of `project`, newest first by `created_at` then id.
    /// When `open_only` is true, only changesets with a Pending item are returned.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_project(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> AppResult<Vec<Changeset>>;
}

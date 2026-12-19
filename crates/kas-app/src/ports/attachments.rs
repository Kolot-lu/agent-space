//! Persistence for chat attachment records.

use crate::AppResult;
use kas_domain::{Attachment, AttachmentId, ProjectId};

/// Persistence for [`Attachment`] metadata (file bytes live in [`super::AttachmentFiles`]).
#[async_trait::async_trait]
pub trait AttachmentRepo: Send + Sync {
    /// Upserts an attachment by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, attachment: &Attachment) -> AppResult<()>;

    /// Loads an attachment by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: AttachmentId) -> AppResult<Option<Attachment>>;

    /// Newest `limit` attachments of `project`, newest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_project(&self, project: ProjectId, limit: usize)
    -> AppResult<Vec<Attachment>>;

    /// Finds an attachment in `project` with the given content hash, if any.
    ///
    /// When several rows share the hash, the oldest record is returned.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn find_by_hash(&self, project: ProjectId, sha256: &str)
    -> AppResult<Option<Attachment>>;
}

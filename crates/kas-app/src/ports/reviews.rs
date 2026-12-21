//! Persistence for task-review records.

use crate::AppResult;
use kas_domain::{ProjectId, ReviewId, TaskId, TaskReviewRecord};

/// Persistence for [`TaskReviewRecord`]s.
#[async_trait::async_trait]
pub trait ReviewRepo: Send + Sync {
    /// Upserts a review by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, record: &TaskReviewRecord) -> AppResult<()>;

    /// Loads a review by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: ReviewId) -> AppResult<Option<TaskReviewRecord>>;

    /// Newest review for `task`, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn latest_for_task(&self, task: TaskId) -> AppResult<Option<TaskReviewRecord>>;

    /// Oldest Pending review of `project`, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn next_pending(&self, project: ProjectId) -> AppResult<Option<TaskReviewRecord>>;

    /// The Running review of `project`, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn running(&self, project: ProjectId) -> AppResult<Option<TaskReviewRecord>>;

    /// Reviews of `task`, oldest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_for_task(&self, task: TaskId) -> AppResult<Vec<TaskReviewRecord>>;
}

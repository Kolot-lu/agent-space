//! Persistence for coordinator questions.

use crate::AppResult;
use kas_domain::{AgentId, ProjectId, Question, QuestionId, TaskId};
use time::OffsetDateTime;

/// Persistence for [`Question`]s.
#[async_trait::async_trait]
pub trait QuestionRepo: Send + Sync {
    /// Upserts a question by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, question: &Question) -> AppResult<()>;

    /// Loads a question by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: QuestionId) -> AppResult<Option<Question>>;

    /// Newest `limit` questions of `project`, newest first by `created_at` then id.
    /// When `open_only` is true, only [`kas_domain::QuestionStatus::Open`] and
    /// [`kas_domain::QuestionStatus::Escalated`] rows are returned.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_project(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> AppResult<Vec<Question>>;

    /// Open and escalated questions asked by `asker`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_open_by_asker(&self, asker: AgentId) -> AppResult<Vec<Question>>;

    /// Questions linked to `task`, oldest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_task(&self, task: TaskId) -> AppResult<Vec<Question>>;

    /// Newest answered question in `project` with `fingerprint` answered at or after `since`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn find_answered_by_fingerprint(
        &self,
        project: ProjectId,
        fingerprint: &str,
        since: OffsetDateTime,
    ) -> AppResult<Option<Question>>;
}

//! Persistence for stored reports and project-feed entries.

use crate::AppResult;
use kas_domain::{AgentId, FeedEntry, FeedEntryId, ProjectId, Report, ReportId, TaskId};

/// Persistence for [`Report`]s.
#[async_trait::async_trait]
pub trait ReportRepo: Send + Sync {
    /// Upserts a report by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, report: &Report) -> AppResult<()>;

    /// Loads a report by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: ReportId) -> AppResult<Option<Report>>;

    /// Newest `limit` reports of `project`, newest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Report>>;

    /// Reports for `task`, oldest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_task(&self, task: TaskId) -> AppResult<Vec<Report>>;

    /// Newest report for `agent`, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn latest_by_agent(&self, agent: AgentId) -> AppResult<Option<Report>>;
}

/// Persistence for [`FeedEntry`]s.
#[async_trait::async_trait]
pub trait FeedRepo: Send + Sync {
    /// Appends a feed entry.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn append(&self, entry: &FeedEntry) -> AppResult<()>;

    /// Newest first, entries strictly older than `before` when given.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(
        &self,
        project: ProjectId,
        before: Option<FeedEntryId>,
        limit: usize,
    ) -> AppResult<Vec<FeedEntry>>;
}

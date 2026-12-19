//! Persistence for cached module summaries.

use crate::AppResult;
use kas_domain::{ModuleSummary, ProjectId};

/// Persistence for [`ModuleSummary`]s, upserted by `(project, path)`.
#[async_trait::async_trait]
pub trait SummaryRepo: Send + Sync {
    /// Upserts a summary by `(project, path)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, summary: &ModuleSummary) -> AppResult<()>;

    /// Loads a summary; missing paths yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, project: ProjectId, path: &str) -> AppResult<Option<ModuleSummary>>;
}

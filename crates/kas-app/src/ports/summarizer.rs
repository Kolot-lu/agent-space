//! One-shot module summarizer.

use crate::AppResult;
use kas_domain::{ProjectId, RepoId};

/// Input for [`Summarizer::summarize`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryRequest {
    /// Owning project.
    pub project: ProjectId,
    /// Repository whose working tree the summarizer should use.
    pub repo: RepoId,
    /// Folder path; `""` is the project overview.
    pub path: String,
    /// Text the model should summarise.
    pub input: String,
    /// Soft word cap for the summary.
    pub max_words: u32,
}

/// Produces a short summary of a module or project.
#[async_trait::async_trait]
pub trait Summarizer: Send + Sync {
    /// Summarises `request`.
    ///
    /// # Errors
    /// Returns model failures as [`crate::AppError::Provider`].
    async fn summarize(&self, request: SummaryRequest) -> AppResult<String>;
}

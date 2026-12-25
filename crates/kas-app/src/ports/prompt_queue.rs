//! Persistence for prompts queued behind a running turn.

use crate::AppResult;
use kas_domain::{AgentId, QueuedPrompt, QueuedPromptId};

/// Stores [`QueuedPrompt`]s per agent, oldest first.
#[async_trait::async_trait]
pub trait PromptQueueRepo: Send + Sync {
    /// Lists the agent's queued prompts, oldest first (ties by id).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(&self, agent: AgentId) -> AppResult<Vec<QueuedPrompt>>;

    /// Loads one queued prompt.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: QueuedPromptId) -> AppResult<Option<QueuedPrompt>>;

    /// Inserts or replaces a queued prompt by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, prompt: &QueuedPrompt) -> AppResult<()>;

    /// Deletes the given prompts; unknown ids are ignored.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn remove(&self, ids: &[QueuedPromptId]) -> AppResult<()>;
}

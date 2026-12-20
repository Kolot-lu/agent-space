//! Persistence for context packs delivered when a task is assigned.

use crate::AppResult;
use kas_domain::{AgentId, ContextPack, TaskId};
use time::OffsetDateTime;

/// The pack that was delivered to an agent, stored so the UI can show it later.
///
/// Snapshots are append-only. A reassignment adds another row; readers take the latest
/// for the task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextSnapshot {
    /// Task the pack was built for.
    pub task: TaskId,
    /// Agent that received the pack.
    pub agent: AgentId,
    /// Delivered pack.
    pub pack: ContextPack,
    /// When the pack was delivered.
    pub delivered_at: OffsetDateTime,
}

/// Append-only store of delivered context packs.
#[async_trait::async_trait]
pub trait ContextSnapshotRepo: Send + Sync {
    /// Appends `snapshot`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, snapshot: &ContextSnapshot) -> AppResult<()>;

    /// Latest snapshot for `task` by `delivered_at`, then insertion order.
    ///
    /// Missing tasks yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn latest(&self, task: TaskId) -> AppResult<Option<ContextSnapshot>>;
}

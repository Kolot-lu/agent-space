//! Persistence for rule metadata stored next to memory records.

use crate::AppResult;
use kas_domain::{MemoryRecordId, ProjectId, RuleMeta};

/// Store for [`RuleMeta`] rows keyed by the rule's memory record.
#[async_trait::async_trait]
pub trait RuleRepo: Send + Sync {
    /// Upserts metadata by record id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, meta: &RuleMeta) -> AppResult<()>;

    /// Loads metadata by record id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, record: MemoryRecordId) -> AppResult<Option<RuleMeta>>;

    /// Lists metadata whose memory record belongs to `project`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(&self, project: ProjectId) -> AppResult<Vec<RuleMeta>>;
}

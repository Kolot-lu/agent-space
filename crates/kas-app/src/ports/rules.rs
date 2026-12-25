//! Persistence for rule metadata stored next to memory records.

use crate::AppResult;
use kas_domain::{MemoryRecordId, ProjectId, RuleMeta};
use time::OffsetDateTime;

/// One coordinator decision inside a review batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleBatchRow {
    /// Batch id, shared by every decision of one review call.
    pub batch: String,
    /// Project that owns the rule.
    pub project: ProjectId,
    /// Decided rule.
    pub rule: MemoryRecordId,
    /// True when the rule was approved, false when it was rejected.
    pub approved: bool,
    /// When the batch was applied.
    pub at: OffsetDateTime,
    /// True once the batch was undone.
    pub undone: bool,
}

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

    /// Stores the decisions of one applied batch.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_batch(&self, rows: &[RuleBatchRow]) -> AppResult<()>;

    /// Rows of one batch of `project`; empty when unknown.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn batch(&self, project: ProjectId, batch: &str) -> AppResult<Vec<RuleBatchRow>>;

    /// Rows of the newest batch of `project`; empty when there is none.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn last_batch(&self, project: ProjectId) -> AppResult<Vec<RuleBatchRow>>;

    /// Marks every row of the batch as undone.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn mark_batch_undone(&self, batch: &str) -> AppResult<()>;
}

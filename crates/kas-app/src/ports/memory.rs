//! Persistence for authored memory records.

use crate::AppResult;
use kas_domain::{MemoryKind, MemoryRecord, MemoryRecordId, ProjectId, RecordStatus};

/// Filter for [`MemoryRepo::list`]. Empty `kinds` / `statuses` mean no filter on that field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordFilter {
    /// Kinds to keep; empty means every kind.
    pub kinds: Vec<MemoryKind>,
    /// Statuses to keep; empty means every status.
    pub statuses: Vec<RecordStatus>,
    /// Exact tag match, if set.
    pub tag: Option<String>,
    /// Keep records that have a path link starting with this prefix.
    pub path_prefix: Option<String>,
    /// Maximum records to return, newest first.
    pub limit: usize,
}

/// Persistence for [`MemoryRecord`]s.
#[async_trait::async_trait]
pub trait MemoryRepo: Send + Sync {
    /// Upserts a record by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, record: &MemoryRecord) -> AppResult<()>;

    /// Loads a record by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: MemoryRecordId) -> AppResult<Option<MemoryRecord>>;

    /// Lists records of `project` matching `filter`, newest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(&self, project: ProjectId, filter: &RecordFilter)
    -> AppResult<Vec<MemoryRecord>>;
}

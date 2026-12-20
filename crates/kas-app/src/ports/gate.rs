//! Completion gate checked before a worker task moves to review.

use crate::AppResult;
use kas_domain::{DaemonCheck, MemoryRecordId, Task};

/// One failing daemon check on a rule that applied to the task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateFailure {
    /// Rule that required the check.
    pub rule: MemoryRecordId,
    /// Rule title shown to the worker.
    pub title: String,
    /// Daemon check that failed.
    pub check: DaemonCheck,
    /// Why the check failed.
    pub detail: String,
}

/// Runs daemon checks for a task before [`crate::TaskService::complete`].
#[async_trait::async_trait]
pub trait CompletionGate: Send + Sync {
    /// Evaluates checks that apply to `task`. An empty list means the task may complete.
    ///
    /// # Errors
    /// Returns port or rule-service failures. Check failures are returned as [`GateFailure`]s.
    async fn check(&self, task: &Task) -> AppResult<Vec<GateFailure>>;
}

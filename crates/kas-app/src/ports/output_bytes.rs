//! Command-output byte counters: raw printed vs delivered to agents.

use crate::AppResult;
use kas_domain::{AgentId, CommandId, ProjectId};
use time::OffsetDateTime;

/// Which run a counter row belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputRunRef {
    /// Command run id.
    pub run: CommandId,
    /// Owning project.
    pub project: ProjectId,
    /// Agent that started the run, if any.
    pub agent: Option<AgentId>,
    /// The run's `queued_at`; windows filter on it.
    pub at: OffsetDateTime,
}

/// Raw vs delivered bytes; `kept_out` = raw − delivered (saturating).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OutputBytes {
    /// Bytes the command printed (`line.len() + 1` per line).
    pub raw_bytes: u64,
    /// Bytes KAS handed to agents about this run.
    pub delivered_bytes: u64,
}

impl OutputBytes {
    /// Bytes kept out of agent context (`raw − delivered`, saturating).
    #[must_use]
    pub const fn kept_out(self) -> u64 {
        self.raw_bytes.saturating_sub(self.delivered_bytes)
    }
}

/// Filter for totals; `None` = all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputBytesFilter {
    /// Restrict to one project; `None` is all projects.
    pub project: Option<ProjectId>,
    /// Restrict to one agent; `None` is all agents.
    pub agent: Option<AgentId>,
    /// Inclusive lower bound on the run's queued time.
    pub since: OffsetDateTime,
}

/// Persistence for per-run command output byte counters.
#[async_trait::async_trait]
pub trait OutputBytesRepo: Send + Sync {
    /// Upserts the row for `run` and sets its raw byte count (called once when the run ends).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn set_raw(&self, run: &OutputRunRef, raw_bytes: u64) -> AppResult<()>;

    /// Upserts the row for `run` and adds `bytes` to its delivered count.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn add_delivered(&self, run: &OutputRunRef, bytes: u64) -> AppResult<()>;

    /// Sums rows matching `filter`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn totals(&self, filter: OutputBytesFilter) -> AppResult<OutputBytes>;
}

//! Per-agent append-only event log port.

use crate::AppResult;
use kas_domain::{AgentEvent, AgentEventKind, AgentId};
use time::OffsetDateTime;

/// Ordered timeline of [`AgentEvent`]s for each agent.
#[async_trait::async_trait]
pub trait EventLog: Send + Sync {
    /// Appends an event, assigning the next `seq` for this agent (first event has seq 1).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn append(
        &self,
        agent: AgentId,
        at: OffsetDateTime,
        kind: AgentEventKind,
    ) -> AppResult<AgentEvent>;

    /// Events with `seq > after_seq`, ascending, at most `limit`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn tail(
        &self,
        agent: AgentId,
        after_seq: u64,
        limit: usize,
    ) -> AppResult<Vec<AgentEvent>>;

    /// Highest sequence number for the agent, if any events exist.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn last_seq(&self, agent: AgentId) -> AppResult<Option<u64>>;
}

//! Shared agent lookups for limit timers.

use kas_domain::{Agent, AgentId, AgentStatus};

/// Whether `id` is present in `agents` and currently waiting on a limit.
#[must_use]
pub(super) fn is_waiting_on_limit(agents: &[Agent], id: AgentId) -> bool {
    agents
        .iter()
        .any(|agent| agent.id() == id && matches!(agent.status(), AgentStatus::WaitingLimit { .. }))
}

//! Port for delivering mailbox digests into a live agent session.

use crate::AppResult;
use kas_domain::AgentId;

/// Delivers a mailbox digest as a new prompt to a live session (implemented later by `AgentService`).
#[async_trait::async_trait]
pub trait MessageDeliverer: Send + Sync {
    /// Sends an inbox digest prompt to the agent's live session.
    ///
    /// # Errors
    /// Returns provider or runtime failures from the session.
    async fn deliver_inbox_prompt(&self, agent: AgentId, body: String) -> AppResult<()>;
}

/// Deliverer that accepts prompts and drops them (startup recovery / unwired UI).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopDeliverer;

#[async_trait::async_trait]
impl MessageDeliverer for NoopDeliverer {
    async fn deliver_inbox_prompt(&self, _agent: AgentId, _body: String) -> AppResult<()> {
        Ok(())
    }
}

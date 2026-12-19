//! Records human user messages on an agent's timeline.

use super::AgentService;
use crate::{AppEvent, AppResult};
use kas_domain::{AgentEvent, AgentEventKind, AgentId, AttachmentId};

impl AgentService {
    /// Appends a `UserMessage` event to the agent's timeline and publishes it.
    pub async fn record_user_message(&self, agent: AgentId, text: &str) -> AppResult<AgentEvent> {
        self.record_user_message_with(agent, text, Vec::new()).await
    }

    /// Appends a `UserMessage` with attachment ids and publishes it.
    pub(super) async fn record_user_message_with(
        &self,
        agent: AgentId,
        text: &str,
        attachments: Vec<AttachmentId>,
    ) -> AppResult<AgentEvent> {
        let at = self.deps.clock.now();
        let event = self
            .deps
            .event_log
            .append(
                agent,
                at,
                AgentEventKind::UserMessage {
                    text: text.to_owned(),
                    attachments,
                },
            )
            .await?;
        self.deps.bus.publish(AppEvent::AgentEventAppended {
            event: event.clone(),
        });
        Ok(event)
    }
}

//! Prompts queued behind an agent's running turn: list, edit, remove, clear, send now.

use super::{Handler, mapped};
use crate::mapping;
use kas_app::{AppResult, ProjectScope, PromptDelivery};
use kas_protocol::{CommandOutput, Outcome};
use std::future::Future;

impl Handler {
    pub(super) async fn list_queued_prompts(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            mapped(
                self.agents.queued_prompts(ProjectScope::Owner, id).await,
                |items| CommandOutput::QueuedPrompts {
                    prompts: items.iter().map(mapping::queued_prompt).collect(),
                },
            )
        })
        .await
    }

    pub(super) async fn update_queued_prompt(
        &self,
        prompt: kas_protocol::QueuedPromptId,
        text: String,
    ) -> Outcome {
        with_queued_prompt_id(&prompt, |id| async move {
            mapped(
                self.agents
                    .update_queued_prompt(ProjectScope::Owner, id, text)
                    .await,
                |saved| CommandOutput::QueuedPrompt {
                    prompt: mapping::queued_prompt(&saved),
                },
            )
        })
        .await
    }

    pub(super) async fn remove_queued_prompt(
        &self,
        prompt: kas_protocol::QueuedPromptId,
    ) -> Outcome {
        with_queued_prompt_id(&prompt, |id| async move {
            mapped(
                self.agents
                    .remove_queued_prompt(ProjectScope::Owner, id)
                    .await,
                |()| CommandOutput::Done,
            )
        })
        .await
    }

    pub(super) async fn clear_prompt_queue(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            mapped(
                self.agents
                    .clear_prompt_queue(ProjectScope::Owner, id)
                    .await,
                |()| CommandOutput::Done,
            )
        })
        .await
    }

    pub(super) async fn send_queued_now(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            delivery_outcome(self.agents.send_queued_now(ProjectScope::Owner, id).await)
        })
        .await
    }
}

/// Maps what happened to a prompt (or the failure) onto the wire.
pub(super) fn delivery_outcome(result: AppResult<PromptDelivery>) -> Outcome {
    mapped(result, |delivery| CommandOutput::PromptDelivery {
        delivery: mapping::prompt_delivery(delivery),
    })
}

async fn with_queued_prompt_id<F, Fut>(prompt: &kas_protocol::QueuedPromptId, f: F) -> Outcome
where
    F: FnOnce(kas_domain::QueuedPromptId) -> Fut,
    Fut: Future<Output = Outcome>,
{
    match mapping::parse_queued_prompt_id(prompt) {
        Ok(id) => f(id).await,
        Err(error) => Outcome::Failure { error },
    }
}

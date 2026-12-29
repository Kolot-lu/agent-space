//! Prompts queued behind a running turn: listing, editing and delivery when the turn ends.

use super::AgentService;
use super::steer::turn_in_flight;
use super::wake::needs_start;
use crate::ports::PromptDelivery;
use crate::{AppError, AppEvent, AppResult, ProjectScope};
use kas_domain::{AgentId, AgentStatus, QueuedPrompt, QueuedPromptId};

impl AgentService {
    /// The agent's queued prompts, oldest first.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a missing agent, or storage failures.
    pub async fn queued_prompts(
        &self,
        scope: ProjectScope,
        agent: AgentId,
    ) -> AppResult<Vec<QueuedPrompt>> {
        self.load_scoped_agent(scope, agent).await?;
        self.deps.prompt_queue.list(agent).await
    }

    /// Replaces the text of a queued prompt that has not been sent yet.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the prompt is gone (already sent or removed),
    /// [`AppError::Domain`] for blank text without attachments, or storage failures.
    pub async fn update_queued_prompt(
        &self,
        scope: ProjectScope,
        id: QueuedPromptId,
        text: String,
    ) -> AppResult<QueuedPrompt> {
        let mut prompt = self.load_queued(scope, id).await?;
        prompt.set_text(text)?;
        self.deps.prompt_queue.save(&prompt).await?;
        self.publish_prompt_queue(prompt.agent()).await?;
        Ok(prompt)
    }

    /// Removes one queued prompt.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the prompt is gone, or storage failures.
    pub async fn remove_queued_prompt(
        &self,
        scope: ProjectScope,
        id: QueuedPromptId,
    ) -> AppResult<()> {
        let prompt = self.load_queued(scope, id).await?;
        self.deps.prompt_queue.remove(&[id]).await?;
        self.publish_prompt_queue(prompt.agent()).await.map(|_| ())
    }

    /// Removes every queued prompt of the agent.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a missing agent, or storage failures.
    pub async fn clear_prompt_queue(&self, scope: ProjectScope, agent: AgentId) -> AppResult<()> {
        let ids: Vec<QueuedPromptId> = self
            .queued_prompts(scope, agent)
            .await?
            .iter()
            .map(QueuedPrompt::id)
            .collect();
        self.deps.prompt_queue.remove(&ids).await?;
        self.publish_prompt_queue(agent).await.map(|_| ())
    }

    /// Sends the queued prompts now (after Stop, when they wait on an idle or paused agent).
    ///
    /// # Errors
    /// [`AppError::Validation`] while a turn runs (they go out when it ends) or when nothing
    /// is queued; storage or provider failures.
    pub async fn send_queued_now(
        &self,
        scope: ProjectScope,
        agent: AgentId,
    ) -> AppResult<PromptDelivery> {
        let loaded = self.load_scoped_agent(scope, agent).await?;
        if turn_in_flight(loaded.status()) {
            return Err(AppError::Validation(
                "the agent is working; queued messages go out when its turn ends".to_owned(),
            ));
        }
        // Sending is the user going on with a paused agent.
        if !self.deps.prompt_queue.list(agent).await?.is_empty() {
            self.unpause(agent).await?;
        }
        self.drain_prompt_queue(agent)
            .await?
            .ok_or_else(|| AppError::Validation("no queued messages to send".to_owned()))
    }

    /// Sends every queued prompt as one prompt when the agent can take it (idle, or asleep and
    /// woken); `None` when nothing was sent. Items stay queued on failure.
    pub(super) async fn drain_prompt_queue(
        &self,
        id: AgentId,
    ) -> AppResult<Option<PromptDelivery>> {
        self.drain(id, false).await
    }

    /// As [`Self::drain_prompt_queue`], but also while the status shows a turn that nothing
    /// ends.
    pub(super) async fn drain_past_stale_turn(
        &self,
        id: AgentId,
    ) -> AppResult<Option<PromptDelivery>> {
        self.drain(id, true).await
    }

    async fn drain(&self, id: AgentId, stale_turn: bool) -> AppResult<Option<PromptDelivery>> {
        let sends = self.liveness.delivery_lock(id);
        let _sending = sends.lock().await;
        let (agent, items) = {
            let gate = self.liveness.session_lock(id);
            let _held = gate.lock().await;
            let agent = self.load_agent(id).await?;
            let ready = matches!(agent.status(), AgentStatus::Idle)
                || needs_start(agent.status())
                || (stale_turn && turn_in_flight(agent.status()));
            if !ready {
                return Ok(None);
            }
            (agent, self.deps.prompt_queue.list(id).await?)
        };
        if items.is_empty() {
            return Ok(None);
        }
        for item in items.iter().filter(|item| item.record_on_delivery()) {
            self.record_user_message_with(id, item.text(), item.attachments().to_vec())
                .await?;
        }
        let (text, attachments) = joined(&items);
        let input = self.queued_input(&agent, &text, &attachments).await;
        match self.prompt_session(id, input, true).await {
            Ok(delivery) => {
                let ids: Vec<QueuedPromptId> = items.iter().map(QueuedPrompt::id).collect();
                self.deps.prompt_queue.remove(&ids).await?;
                self.publish_prompt_queue(id).await?;
                Ok(Some(delivery))
            }
            Err(err) => {
                // The timeline already shows them; a later delivery must not repeat them.
                for item in items {
                    self.deps.prompt_queue.save(&item.without_record()).await?;
                }
                match err {
                    AppError::Busy(_) => Ok(None),
                    other => Err(other),
                }
            }
        }
    }

    /// Lists the agent's queue and publishes it.
    pub(super) async fn publish_prompt_queue(
        &self,
        agent: AgentId,
    ) -> AppResult<Vec<QueuedPrompt>> {
        let items = self.deps.prompt_queue.list(agent).await?;
        self.deps.bus.publish(AppEvent::PromptQueueChanged {
            agent,
            items: items.clone(),
        });
        Ok(items)
    }

    async fn load_queued(
        &self,
        scope: ProjectScope,
        id: QueuedPromptId,
    ) -> AppResult<QueuedPrompt> {
        let prompt = crate::services::lookup::not_found(
            "queued_prompt",
            id.to_string(),
            self.deps.prompt_queue.get(id).await?,
        )?;
        self.load_scoped_agent(scope, prompt.agent()).await?;
        Ok(prompt)
    }
}

/// One prompt from several queued ones: texts separated by a blank line, attachments merged.
fn joined(items: &[QueuedPrompt]) -> (String, Vec<kas_domain::AttachmentId>) {
    let text = items
        .iter()
        .map(QueuedPrompt::text)
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    let attachments = items
        .iter()
        .flat_map(|item| item.attachments().iter().copied())
        .collect();
    (text, attachments)
}

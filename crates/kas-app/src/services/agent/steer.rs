//! Input that may arrive during a running turn: direct prompt, live steering or the queue.

use super::AgentService;
use super::permissions::cancel_request;
use crate::ports::{PromptDelivery, PromptInput, SteerOutcome};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentStatus, AttachmentId, QueuedPrompt, QueuedPromptId,
};
use std::time::Duration;

/// How long a message waits for the end of a turn the session no longer runs.
const TURN_END_LIMIT: Duration = Duration::from_secs(5);

/// A message to deliver: text, attachment ids and whether the timeline shows it as the user's.
pub(super) struct Incoming {
    pub(super) text: String,
    pub(super) attachments: Vec<AttachmentId>,
    /// Record a `UserMessage` when the agent receives it (human input).
    pub(super) record: bool,
}

/// Where a message went.
enum Routed {
    Done(PromptDelivery),
    /// The session has no turn open, though the status of the agent says one runs.
    NoTurn(Incoming),
}

/// A turn is running: a prompt now would be refused, so input steers or waits.
pub(super) fn turn_in_flight(status: &AgentStatus) -> bool {
    matches!(
        status,
        AgentStatus::Running | AgentStatus::WaitingPermission
    )
}

impl AgentService {
    /// Sends agent text (another agent's `send_input`): prompts an idle agent, steers a running
    /// turn when the provider can, and otherwise queues it for when the turn ends.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a missing agent, storage or provider failures.
    pub async fn send_or_queue(
        &self,
        scope: ProjectScope,
        id: AgentId,
        text: String,
    ) -> AppResult<PromptDelivery> {
        self.load_scoped_agent(scope, id).await?;
        let incoming = Incoming {
            text,
            attachments: Vec::new(),
            record: false,
        };
        self.deliver(id, incoming).await
    }

    /// Routes one message: direct prompt when no turn runs, else steering or the queue.
    ///
    /// A message sent while older ones wait (for example after Stop) joins them, and they all
    /// go out together. A message from the user makes a paused agent go on; other input
    /// waits for that. One that finds the turn over waits for its end to be handled, and
    /// goes out anyway when nothing ends it.
    pub(super) async fn deliver(
        &self,
        id: AgentId,
        incoming: Incoming,
    ) -> AppResult<PromptDelivery> {
        self.refuse_while_draining(Some(id))?;
        if incoming.record {
            self.unpause(id).await?;
        }
        // Listening before the status is read, so that no turn end slips in between.
        let mut ends = self.liveness.turn_ends(id);
        let incoming = match self.route(id, incoming).await? {
            Routed::Done(delivery) => return Ok(delivery),
            Routed::NoTurn(incoming) => incoming,
        };
        // The end of the turn may still be on its way here.
        let ended = tokio::time::timeout(TURN_END_LIMIT, ends.changed())
            .await
            .is_ok();
        match self.route(id, incoming).await? {
            Routed::Done(delivery) => Ok(delivery),
            // The next turn is about to open.
            Routed::NoTurn(incoming) if ended => self.queue_for_turn(id, incoming).await,
            Routed::NoTurn(incoming) => self.send_past_stale_turn(id, incoming).await,
        }
    }

    async fn route(&self, id: AgentId, incoming: Incoming) -> AppResult<Routed> {
        let gate = self.liveness.session_lock(id);
        let held = gate.lock().await;
        let agent = self.load_agent(id).await?;
        if matches!(agent.status(), AgentStatus::Paused) {
            return self.queue_for_turn(id, incoming).await.map(Routed::Done);
        }
        if turn_in_flight(agent.status()) {
            let routed = self.steer_or_queue(&agent, incoming).await;
            drop(held);
            return routed;
        }
        let waiting = !self.deps.prompt_queue.list(id).await?.is_empty();
        drop(held);
        if waiting {
            let queued = self.queue_for_turn(id, incoming).await?;
            let sent = self.drain_prompt_queue(id).await?;
            return Ok(Routed::Done(sent.unwrap_or(queued)));
        }
        if incoming.record {
            self.record_user_message_with(id, &incoming.text, incoming.attachments.clone())
                .await?;
        }
        let input = self
            .queued_input(&agent, &incoming.text, &incoming.attachments)
            .await;
        let delivery = match self.prompt_session(id, input, incoming.record).await {
            // Lost the race with a turn that just started: wait for it instead of failing.
            Err(AppError::Busy(_)) => {
                let shown = Incoming {
                    record: false,
                    ..incoming
                };
                self.queue_for_turn(id, shown).await
            }
            other => other,
        };
        delivery.map(Routed::Done)
    }

    /// Nothing ends the turn the status still shows: the message goes out as a prompt, with
    /// whatever already waits. A session that has a turn open after all refuses it, and it
    /// stays queued.
    async fn send_past_stale_turn(
        &self,
        id: AgentId,
        incoming: Incoming,
    ) -> AppResult<PromptDelivery> {
        let waiting = matches!(
            self.load_agent(id).await?.status(),
            AgentStatus::WaitingPermission
        );
        // Asked before this prompt, so in a turn that is over if the session takes it.
        let asked = self.deps.permissions.list_pending(&[id]).await?;
        let queued = self.queue_for_turn(id, incoming).await?;
        let Some(delivery) = self.drain_past_stale_turn(id).await? else {
            return Ok(queued);
        };
        for request in asked {
            cancel_request(&self.deps, request).await?;
        }
        if waiting {
            self.update_agent(id, |agent| {
                if matches!(agent.status(), AgentStatus::WaitingPermission) {
                    agent.apply(AgentCommand::PermissionResolved)?;
                }
                Ok(())
            })
            .await?;
        }
        Ok(delivery)
    }

    async fn steer_or_queue(&self, agent: &Agent, incoming: Incoming) -> AppResult<Routed> {
        let session = self.require_session(agent.id()).ok();
        if let Some(session) = session.filter(|session| session.supports_steering()) {
            let input = self
                .queued_input(agent, &incoming.text, &incoming.attachments)
                .await;
            match session.steer(input).await {
                Ok(SteerOutcome::Injected) => {
                    if incoming.record {
                        self.record_user_message_with(
                            agent.id(),
                            &incoming.text,
                            incoming.attachments,
                        )
                        .await?;
                    }
                    return Ok(Routed::Done(PromptDelivery::Steered));
                }
                Ok(SteerOutcome::NotRunning) => return Ok(Routed::NoTurn(incoming)),
                Ok(SteerOutcome::Unsupported) => {}
                Err(err) => {
                    tracing::warn!(agent_id = %agent.id(), %err, "steering failed; queueing instead");
                }
            }
        }
        let queued = self.queue_for_turn(agent.id(), incoming).await;
        queued.map(Routed::Done)
    }

    /// Stores a message until the running turn ends.
    async fn queue_for_turn(&self, id: AgentId, incoming: Incoming) -> AppResult<PromptDelivery> {
        let prompt_id = QueuedPromptId::from_uuid(self.deps.ids.next_uuid());
        let mut prompt = QueuedPrompt::new(
            prompt_id,
            id,
            incoming.text,
            incoming.attachments,
            self.deps.clock.now(),
        )?;
        if !incoming.record {
            prompt = prompt.without_record();
        }
        self.deps.prompt_queue.save(&prompt).await?;
        let items = self.publish_prompt_queue(id).await?;
        let position = items
            .iter()
            .position(|item| item.id() == prompt_id)
            .map_or(items.len(), |index| index + 1);
        Ok(PromptDelivery::QueuedForTurn {
            id: prompt_id,
            position: u32::try_from(position).unwrap_or(u32::MAX),
        })
    }

    /// Prompt input for stored text and attachment ids; attachments deleted since are skipped.
    pub(super) async fn queued_input(
        &self,
        agent: &Agent,
        text: &str,
        attachments: &[AttachmentId],
    ) -> PromptInput {
        let mut loaded = Vec::with_capacity(attachments.len());
        for id in attachments {
            match self
                .load_prompt_attachments(agent.project_id(), std::slice::from_ref(id))
                .await
            {
                Ok(mut found) => loaded.append(&mut found),
                Err(err) => tracing::warn!(attachment = %id, %err, "skipping queued attachment"),
            }
        }
        let redactor = match self.redaction() {
            Some(redaction) => redaction.ensure(agent.project_id()).await.ok(),
            None => None,
        };
        PromptInput {
            text: text.to_owned(),
            attachments: loaded,
            redactor,
        }
    }
}

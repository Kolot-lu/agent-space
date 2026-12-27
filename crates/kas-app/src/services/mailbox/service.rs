//! [`MailboxService`] send, inbox, mark-read and auto-delivery.

use super::DeliveryPolicy;
use super::guard::LoopGuard;
use crate::ports::{FeedRepo, MessageDeliverer};
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{
    Agent, AgentId, AgentStatus, Message, MessageId, ProjectId, Recipient, RoleName, Sender,
};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

/// Sends and delivers mailbox messages according to recipient agent status.
pub struct MailboxService {
    pub(super) deps: Deps,
    pub(super) deliverer: Arc<dyn MessageDeliverer>,
    pub(super) policy: DeliveryPolicy,
    pub(super) guard: LoopGuard,
    pub(super) feed: OnceLock<Arc<dyn FeedRepo>>,
    /// Whether unread mail from before this start has been queued.
    pub(super) restored: AtomicBool,
}

impl MailboxService {
    /// Builds a service with the default [`DeliveryPolicy`].
    #[must_use]
    pub fn new(deps: Deps, deliverer: Arc<dyn MessageDeliverer>) -> Self {
        Self::with_policy(deps, deliverer, DeliveryPolicy::default())
    }

    /// Builds a service with an explicit delivery policy.
    #[must_use]
    pub fn with_policy(
        deps: Deps,
        deliverer: Arc<dyn MessageDeliverer>,
        policy: DeliveryPolicy,
    ) -> Self {
        Self {
            deps,
            deliverer,
            policy,
            guard: LoopGuard::default(),
            feed: OnceLock::new(),
            restored: AtomicBool::new(false),
        }
    }

    /// Lists messages addressed to `agent`, optionally unread only.
    ///
    /// # Errors
    /// Returns storage failures from the message repository.
    pub async fn inbox(&self, agent: AgentId, unread_only: bool) -> AppResult<Vec<Message>> {
        self.deps.messages.inbox(agent, unread_only).await
    }

    /// Marks a message read and publishes [`AppEvent::MessageSaved`].
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, or storage failures.
    pub async fn mark_read(&self, id: MessageId) -> AppResult<Message> {
        let mut message = self.load_message(id).await?;
        message.mark_read(self.deps.clock.now());
        self.persist(&message).await?;
        Ok(message)
    }

    /// Newest `limit` messages of a project, returned oldest first.
    ///
    /// # Errors
    /// Returns storage failures from the message repository.
    pub async fn list_by_project(
        &self,
        project: ProjectId,
        limit: usize,
    ) -> AppResult<Vec<Message>> {
        self.deps.messages.list_by_project(project, limit).await
    }

    /// Called when an agent's timeline gets `TurnFinished`.
    ///
    /// Delivers pending unread messages when the agent is [`AgentStatus::Idle`] or
    /// [`AgentStatus::Running`] (turn just ended), subject to the loop guard. Hold statuses
    /// (Paused, Stopped, …) leave messages in the inbox.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, deliverer failures, or storage
    /// failures.
    pub async fn on_turn_finished(&self, agent: AgentId) -> AppResult<()> {
        let status = self.load_agent(agent).await?.status().clone();
        if !matches!(status, AgentStatus::Idle | AgentStatus::Running) {
            return Ok(());
        }
        self.deliver_if_allowed(agent).await
    }

    /// Runs after an agent's turn ended: queued prompts go first, then mail as in
    /// [`Self::on_turn_finished`]. After a cancelled turn (Stop) queued prompts and mail both
    /// wait, so the user decides when they go.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, deliverer or storage failures.
    pub async fn after_turn(&self, agent: AgentId, cancelled: bool) -> AppResult<()> {
        let queued = !self.deps.prompt_queue.list(agent).await?.is_empty();
        if queued && (cancelled || self.deliverer.deliver_queued_prompts(agent).await?) {
            return Ok(());
        }
        self.on_turn_finished(agent).await
    }

    pub(super) async fn try_deliver_on_send(&self, agent: AgentId) -> AppResult<()> {
        let status = self.load_agent(agent).await?.status().clone();
        // Idle or Asleep (delivery wakes it) on send; Running waits for `on_turn_finished`;
        // other statuses hold.
        if !matches!(status, AgentStatus::Idle | AgentStatus::Asleep) {
            return Ok(());
        }
        self.deliver_if_allowed(agent).await
    }

    /// Delivers unread mail to an `Idle` agent (after a queued agent started); other statuses
    /// keep it. The loop guard applies.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, deliverer or storage failures.
    pub async fn deliver_pending(&self, agent: AgentId) -> AppResult<()> {
        let loaded = self.load_agent(agent).await?;
        if loaded.is_removed() || !matches!(loaded.status(), AgentStatus::Idle) {
            return Ok(());
        }
        self.deliver_if_allowed(agent).await
    }

    /// Delivers unread mail. Mail of a looping pair stays unread; the rest still goes out.
    async fn deliver_if_allowed(&self, agent: AgentId) -> AppResult<()> {
        let mut batch = self.deps.messages.inbox(agent, true).await?;
        self.hold_loops(agent, &mut batch).await?;
        if batch.is_empty() {
            return Ok(());
        }
        let digest = super::digest::format_digest_with_files(&self.deps, &batch).await?;
        self.deliverer.deliver_inbox_prompt(agent, digest).await?;
        // Mark only after a successful deliver so a failed attempt retries next turn.
        for message in &batch {
            self.mark_read(message.id()).await?;
        }
        self.count_exchanges(agent, &batch).await
    }

    pub(super) async fn require_sender_exists(&self, from: &Sender) -> AppResult<()> {
        let Sender::Agent { id } = from else {
            return Ok(());
        };
        self.load_agent(*id).await?;
        Ok(())
    }

    pub(super) async fn resolve_recipients(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        from: &Sender,
        to: &Recipient,
    ) -> AppResult<Vec<AgentId>> {
        match to {
            Recipient::Agent { id } => {
                let agent = self.load_agent(*id).await?;
                scope.check_ref(&agent)?;
                ProjectScope::Project(project).check_ref(&agent)?;
                if agent.is_removed() {
                    return Err(AppError::Validation(format!(
                        "agent `{}` was removed and gets no mail",
                        agent.name().as_str()
                    )));
                }
                Ok(vec![*id])
            }
            Recipient::Role { name } => {
                let agents = self.deps.agents.list_by_project(project).await?;
                exclude_sender(from, agents_with_role(agents, name)).ok_or_else(|| {
                    AppError::Validation(format!(
                        "no other agent in this project has the role `{name}`"
                    ))
                })
            }
            Recipient::Broadcast => {
                let agents = self.deps.agents.list_by_project(project).await?;
                exclude_sender(from, agents.into_iter().map(|agent| agent.id()).collect())
                    .ok_or_else(|| {
                        AppError::Validation(
                            "no other agent in this project receives broadcasts yet".into(),
                        )
                    })
            }
        }
    }

    async fn load_agent(&self, id: AgentId) -> AppResult<Agent> {
        self.deps
            .agents
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "agent",
                id: id.to_string(),
            })
    }

    async fn load_message(&self, id: MessageId) -> AppResult<Message> {
        self.deps
            .messages
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "message",
                id: id.to_string(),
            })
    }

    pub(super) async fn persist(&self, message: &Message) -> AppResult<()> {
        self.deps.messages.save(message).await?;
        self.deps.bus.publish(AppEvent::MessageSaved {
            message: message.clone(),
        });
        Ok(())
    }
}

fn agents_with_role(agents: Vec<Agent>, role: &RoleName) -> Vec<AgentId> {
    agents
        .into_iter()
        .filter(|agent| agent.role() == role)
        .map(|agent| agent.id())
        .collect()
}

/// Broadcast / role fan-out never delivers back to the sending agent; `None` when nobody is left.
fn exclude_sender(from: &Sender, mut recipients: Vec<AgentId>) -> Option<Vec<AgentId>> {
    if let Sender::Agent { id } = from {
        recipients.retain(|agent| agent != id);
    }
    (!recipients.is_empty()).then_some(recipients)
}

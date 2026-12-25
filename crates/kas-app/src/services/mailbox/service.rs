//! [`MailboxService`] send, inbox, mark-read and auto-delivery.

use super::DeliveryPolicy;
use crate::ports::MessageDeliverer;
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{
    Agent, AgentId, AgentStatus, Message, MessageId, ProjectId, Recipient, RoleName, Sender,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use time::{Duration, OffsetDateTime};

/// Sends and delivers mailbox messages according to recipient agent status.
pub struct MailboxService {
    pub(super) deps: Deps,
    pub(super) deliverer: Arc<dyn MessageDeliverer>,
    policy: DeliveryPolicy,
    /// Timestamps of successful auto-deliveries per agent (loop guard).
    deliveries: Mutex<HashMap<AgentId, Vec<OffsetDateTime>>>,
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
            deliveries: Mutex::new(HashMap::new()),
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
    /// keep it. Loop guard applies.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, deliverer or storage failures.
    pub async fn deliver_pending(&self, agent: AgentId) -> AppResult<()> {
        if !matches!(self.load_agent(agent).await?.status(), AgentStatus::Idle) {
            return Ok(());
        }
        self.deliver_if_allowed(agent).await
    }

    /// Attempts auto-delivery unless the loop guard has already reached the hourly limit.
    ///
    /// After a successful deliver, the timestamp is recorded. When deliveries for this agent in
    /// the last hour are already ≥ `max_auto_deliveries_per_hour`, delivery is skipped and
    /// messages stay unread in the inbox.
    async fn deliver_if_allowed(&self, agent: AgentId) -> AppResult<()> {
        let now = self.deps.clock.now();
        if self.loop_guard_tripped(agent, now) {
            return Ok(());
        }
        let unread = self.deps.messages.inbox(agent, true).await?;
        if unread.is_empty() {
            return Ok(());
        }
        let digest = super::digest::format_digest_with_files(&self.deps, &unread).await?;
        self.deliverer.deliver_inbox_prompt(agent, digest).await?;
        // Mark only after a successful deliver so a failed attempt retries next turn.
        for message in &unread {
            self.mark_read(message.id()).await?;
        }
        self.record_delivery(agent, now);
        Ok(())
    }

    fn loop_guard_tripped(&self, agent: AgentId, now: OffsetDateTime) -> bool {
        let max = self.policy.max_auto_deliveries_per_hour;
        if max == 0 {
            return true;
        }
        let Ok(mut map) = self.deliveries.lock() else {
            return true;
        };
        let window_start = now - Duration::hours(1);
        let entries = map.entry(agent).or_default();
        entries.retain(|at| *at > window_start);
        entries.len() >= max as usize
    }

    fn record_delivery(&self, agent: AgentId, at: OffsetDateTime) {
        if let Ok(mut map) = self.deliveries.lock() {
            map.entry(agent).or_default().push(at);
        }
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

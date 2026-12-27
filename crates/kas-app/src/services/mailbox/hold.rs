//! Applies the loop guard to one delivery: what goes out, what stays, and who is told.

use super::MailboxService;
use super::guard::{Pair, is_work, pair};
use crate::ports::FeedRepo;
use crate::services::feed::append_feed_line;
use crate::{AppError, AppResult};
use kas_domain::{AgentId, AgentStatus, FeedKind, Message};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use time::OffsetDateTime;

/// Events read at a time when looking for work. Streamed text makes hundreds per turn.
const EVENT_PAGE: usize = 500;

impl MailboxService {
    /// Sets the feed that tells the user once when agent mail starts being held.
    pub fn bind_feed(&self, feed: Arc<dyn FeedRepo>) {
        let _ = self.feed.set(feed);
    }

    /// Until when mail from other agents is held for `agent` as a loop, if it is.
    #[must_use]
    pub fn held_until(&self, agent: AgentId) -> Option<OffsetDateTime> {
        self.guard.held_until(agent, self.deps.clock.now())
    }

    /// Delivers held mail that the rule now allows, waking a sleeping agent. The daemon calls
    /// this on a timer; a running agent gets its mail when the turn ends.
    ///
    /// The first call after a start also picks up what storage holds unread for idle and
    /// sleeping agents. Only the first: later, unread mail of an idle agent waits on purpose,
    /// for example after the user stopped its turn.
    pub async fn release_held(&self) {
        if !self.restored.load(Ordering::SeqCst) {
            match self.restore_unread().await {
                Ok(()) => self.restored.store(true, Ordering::SeqCst),
                Err(err) => tracing::warn!(%err, "looking for unread mail failed"),
            }
        }
        for agent in self.guard.held_agents() {
            self.deliver_or_retry(agent).await;
        }
    }

    /// Queues every idle or sleeping agent with unread mail for this and later ticks.
    async fn restore_unread(&self) -> AppResult<()> {
        let now = self.deps.clock.now();
        for project in self.deps.projects.list().await? {
            for agent in self.deps.agents.list_by_project(project.id()).await? {
                let waits = matches!(agent.status(), AgentStatus::Idle | AgentStatus::Asleep);
                // The unread query loads nothing when nothing is unread.
                if waits && !self.inbox(agent.id(), true).await?.is_empty() {
                    self.guard.hold(agent.id(), now);
                }
            }
        }
        Ok(())
    }

    async fn deliver_or_retry(&self, agent: AgentId) {
        match self.try_deliver_on_send(agent).await {
            Ok(()) => {}
            Err(AppError::NotFound { .. }) => self.guard.clear(agent),
            Err(err) => {
                tracing::warn!(%agent, %err, "held mail delivery failed");
                // A hold that ends now is retried on the next tick and shown to nobody.
                self.guard.hold(agent, self.deps.clock.now());
            }
        }
    }

    /// Takes held mail out of `batch` and records that the agent has some.
    pub(super) async fn hold_loops(
        &self,
        agent: AgentId,
        batch: &mut Vec<Message>,
    ) -> AppResult<()> {
        let now = self.deps.clock.now();
        let mut blocked = BTreeSet::new();
        let mut until: Option<OffsetDateTime> = None;
        for sender in self.senders(batch) {
            if let Some(free_at) = self.blocked_until(sender, agent, now).await? {
                blocked.insert(sender);
                until = Some(until.map_or(free_at, |other| other.min(free_at)));
            }
        }
        let Some(until) = until else {
            self.guard.clear(agent);
            return Ok(());
        };
        let project = batch.first().map(Message::project_id);
        batch.retain(|message| {
            self.guard
                .counted_sender(message)
                .is_none_or(|sender| !blocked.contains(&sender))
        });
        if self.guard.hold(agent, until) {
            tracing::warn!(%agent, %until, "agent mail loop; mail is held");
        }
        let mut unnoticed = false;
        for sender in &blocked {
            unnoticed |= self.guard.notice(pair(*sender, agent));
        }
        if unnoticed && let (Some(project), Some(feed)) = (project, self.feed.get()) {
            let text = self.held_notice(agent, &blocked).await?;
            append_feed_line(
                &self.deps,
                feed.as_ref(),
                project,
                FeedKind::Status,
                Some(agent),
                &text,
                true,
            )
            .await?;
        }
        Ok(())
    }

    /// Counts the delivery of `batch` for every pair it has free mail from.
    pub(super) async fn count_exchanges(&self, agent: AgentId, batch: &[Message]) -> AppResult<()> {
        let now = self.deps.clock.now();
        for sender in self.senders(batch) {
            let pair = pair(sender, agent);
            // Work since the last delivery starts the count again before this one joins it.
            let counting = !self.guard.exchanges(pair, now).is_empty();
            if !counting || self.reset_if_worked(pair, now).await? {
                let mut seen = [0; 2];
                for (slot, id) in seen.iter_mut().zip(pair) {
                    *slot = self.deps.event_log.last_seq(id).await?.unwrap_or(0);
                }
                self.guard.checked(pair, seen);
            }
            self.guard.record(pair, now);
        }
        for message in batch {
            self.guard.delivered(message.id());
        }
        Ok(())
    }

    fn senders(&self, batch: &[Message]) -> BTreeSet<AgentId> {
        batch
            .iter()
            .filter_map(|message| self.guard.counted_sender(message))
            .collect()
    }

    /// The time the pair may exchange again, unless it may now. Work by either starts afresh.
    async fn blocked_until(
        &self,
        sender: AgentId,
        agent: AgentId,
        now: OffsetDateTime,
    ) -> AppResult<Option<OffsetDateTime>> {
        let pair = pair(sender, agent);
        let exchanges = self.guard.exchanges(pair, now);
        let max = self.policy.max_exchanges_without_work;
        let Some(until) = exchanges.full_until(max) else {
            self.guard.forget_notice(pair);
            return Ok(None);
        };
        if self.reset_if_worked(pair, now).await? {
            return Ok(None);
        }
        Ok(Some(until))
    }

    /// Starts the count of `pair` again if either has worked since the last check, and
    /// otherwise remembers how far their events were read, so they are read only once.
    async fn reset_if_worked(&self, pair: Pair, now: OffsetDateTime) -> AppResult<bool> {
        let mut seen = self.guard.exchanges(pair, now).seen;
        for (cursor, id) in seen.iter_mut().zip(pair) {
            loop {
                let events = self.deps.event_log.tail(id, *cursor, EVENT_PAGE).await?;
                if events.iter().any(|event| is_work(&event.kind)) {
                    self.guard.reset(pair);
                    return Ok(true);
                }
                let Some(last) = events.last() else {
                    break;
                };
                *cursor = last.seq;
            }
        }
        self.guard.checked(pair, seen);
        Ok(false)
    }

    async fn held_notice(&self, agent: AgentId, senders: &BTreeSet<AgentId>) -> AppResult<String> {
        let mut names = Vec::new();
        for id in std::iter::once(&agent).chain(senders) {
            let name = self.deps.agents.get(*id).await?;
            names.push(name.map_or_else(|| id.to_string(), |found| found.name().to_string()));
        }
        Ok(format!(
            "Mail held: {} exchanged {} messages with no work in between",
            names.join(" and "),
            self.policy.max_exchanges_without_work
        ))
    }
}

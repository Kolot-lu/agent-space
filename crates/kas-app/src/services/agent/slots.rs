//! Live-session cap: reserved starts and the start queue (state only, no I/O).

use crate::ports::{PromptInput, QueuedKind, QueuedStartView};
use kas_domain::{AgentId, ProjectId};
use std::collections::HashSet;
use time::OffsetDateTime;

/// Cap used until the session policy is bound.
pub(crate) const DEFAULT_LIVE_CAP: u32 = 6;

/// One start waiting for a slot.
#[derive(Debug, Clone)]
pub(crate) struct Queued {
    pub(crate) agent: AgentId,
    pub(crate) project: ProjectId,
    pub(crate) kind: QueuedKind,
    pub(crate) since: OffsetDateTime,
    /// Started by the user (UI message): goes ahead of automatic starts.
    pub(crate) user: bool,
    pub(crate) prompt: Option<PromptInput>,
}

/// Reserved starts and the FIFO start queue.
pub(crate) struct Slots {
    cap: u32,
    reserved: HashSet<AgentId>,
    queue: Vec<Queued>,
}

impl Default for Slots {
    fn default() -> Self {
        Self {
            cap: DEFAULT_LIVE_CAP,
            reserved: HashSet::new(),
            queue: Vec::new(),
        }
    }
}

impl Slots {
    pub(crate) fn set_cap(&mut self, cap: u32) {
        self.cap = cap.max(1);
    }

    pub(crate) const fn cap(&self) -> u32 {
        self.cap
    }

    /// Live count: sessions with a process plus starts in progress.
    pub(crate) fn live(&self, sessions: u32) -> u32 {
        sessions.saturating_add(u32::try_from(self.reserved.len()).unwrap_or(u32::MAX))
    }

    pub(crate) fn has_room(&self, sessions: u32) -> bool {
        self.live(sessions) < self.cap
    }

    pub(crate) fn reserve(&mut self, agent: AgentId) {
        self.reserved.insert(agent);
    }

    pub(crate) fn release(&mut self, agent: AgentId) {
        self.reserved.remove(&agent);
    }

    /// 1-based queue position of `agent`.
    pub(crate) fn position(&self, agent: AgentId) -> Option<u32> {
        self.queue
            .iter()
            .position(|entry| entry.agent == agent)
            .and_then(|index| u32::try_from(index + 1).ok())
    }

    /// Queues `entry` (user starts after earlier user starts, ahead of automatic ones). An
    /// agent already queued keeps its place and gets the prompt joined to its pending one.
    /// Returns the 1-based position.
    pub(crate) fn enqueue(&mut self, entry: Queued) -> u32 {
        let agent = entry.agent;
        if let Some(existing) = self.queue.iter_mut().find(|item| item.agent == entry.agent) {
            existing.prompt = join_prompts(existing.prompt.take(), entry.prompt);
            existing.user |= entry.user;
        } else if entry.user {
            let at = self
                .queue
                .iter()
                .position(|item| !item.user)
                .unwrap_or(self.queue.len());
            self.queue.insert(at, entry);
        } else {
            self.queue.push(entry);
        }
        self.position(agent).unwrap_or(u32::MAX)
    }

    pub(crate) fn remove(&mut self, agent: AgentId) -> Option<Queued> {
        let index = self.queue.iter().position(|entry| entry.agent == agent)?;
        Some(self.queue.remove(index))
    }

    pub(crate) fn front(&self) -> Option<AgentId> {
        self.queue.first().map(|entry| entry.agent)
    }

    pub(crate) fn is_queued(&self, agent: AgentId) -> bool {
        self.queue.iter().any(|entry| entry.agent == agent)
    }

    pub(crate) fn queued_views(&self) -> Vec<QueuedStartView> {
        self.queue
            .iter()
            .map(|entry| QueuedStartView {
                agent: entry.agent,
                project: entry.project,
                kind: entry.kind,
                since: entry.since,
                has_prompt: entry.prompt.is_some(),
            })
            .collect()
    }
}

/// Joins two pending prompts: texts separated by a blank line, attachments merged.
pub(crate) fn join_prompts(
    first: Option<PromptInput>,
    second: Option<PromptInput>,
) -> Option<PromptInput> {
    match (first, second) {
        (Some(mut a), Some(b)) => {
            a.text = format!("{}\n\n{}", a.text, b.text);
            a.attachments.extend(b.attachments);
            a.redactor = b.redactor.or(a.redactor);
            Some(a)
        }
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn id(n: u128) -> AgentId {
        AgentId::from_uuid(Uuid::from_u128(n))
    }

    fn entry(n: u128, user: bool, text: Option<&str>) -> Queued {
        Queued {
            agent: id(n),
            project: ProjectId::from_uuid(Uuid::from_u128(99)),
            kind: QueuedKind::Wake,
            since: OffsetDateTime::UNIX_EPOCH,
            user,
            prompt: text.map(PromptInput::text),
        }
    }

    #[test]
    fn room_counts_reserved_starts() {
        let mut slots = Slots::default();
        slots.set_cap(2);
        assert!(slots.has_room(1));
        slots.reserve(id(1));
        assert!(!slots.has_room(1));
        assert_eq!(slots.live(1), 2);
        slots.release(id(1));
        assert!(slots.has_room(1));
    }

    #[test]
    fn user_starts_go_ahead_of_automatic_ones() {
        let mut slots = Slots::default();
        assert_eq!(slots.enqueue(entry(1, false, None)), 1);
        assert_eq!(slots.enqueue(entry(2, false, None)), 2);
        assert_eq!(slots.enqueue(entry(3, true, None)), 1);
        assert_eq!(slots.enqueue(entry(4, true, None)), 2);
        assert_eq!(slots.front(), Some(id(3)));
        assert_eq!(slots.position(id(2)), Some(4));
    }

    #[test]
    fn queued_agent_keeps_its_place_and_joins_prompts() {
        let mut slots = Slots::default();
        slots.enqueue(entry(1, false, Some("first")));
        slots.enqueue(entry(2, false, None));
        assert_eq!(slots.enqueue(entry(1, false, Some("second"))), 1);
        let removed = slots.remove(id(1)).unwrap();
        assert_eq!(removed.prompt.unwrap().text, "first\n\nsecond");
        assert!(!slots.is_queued(id(1)));
        assert_eq!(slots.queued_views().len(), 1);
    }
}

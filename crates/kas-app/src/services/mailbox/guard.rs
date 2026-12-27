//! Loop guard: two agents that only write to each other, with no work in between, are stopped.
//!
//! Only free mail (what an agent writes with `send_message`) is ever held. Command results,
//! system notes, the user's mail, reports, questions, answers and assignments are not.

use crate::services::lock;
use kas_domain::{AgentEventKind, AgentId, Message, MessageId, Sender, ToolKind};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use time::{Duration, OffsetDateTime};

/// Span exchanges are counted over.
const WINDOW: Duration = Duration::hours(1);

/// Tools that run a command or move a task; providers do not classify them as work.
const WORK_TOOLS: [&str; 5] = [
    "run_command",
    "create_task",
    "assign_task",
    "update_task",
    "complete_task",
];

/// Whether an agent event shows work: files changed, a command run or a task moved.
pub(super) fn is_work(event: &AgentEventKind) -> bool {
    let AgentEventKind::ToolCall {
        title, tool_kind, ..
    } = event
    else {
        return false;
    };
    matches!(
        tool_kind,
        ToolKind::Edit | ToolKind::Delete | ToolKind::Move | ToolKind::Execute
    ) || WORK_TOOLS.iter().any(|tool| title.contains(tool))
}

/// Two agents, in a fixed order.
pub(super) type Pair = [AgentId; 2];

pub(super) fn pair(one: AgentId, other: AgentId) -> Pair {
    let mut pair = [one, other];
    pair.sort();
    pair
}

/// Deliveries between a pair since either of them last worked.
#[derive(Clone, Default)]
pub(super) struct Exchanges {
    at: Vec<OffsetDateTime>,
    /// How far each agent's events have been checked for work.
    pub(super) seen: [u64; 2],
}

#[derive(Default)]
pub(super) struct LoopGuard {
    /// Unread messages that may be held.
    free: Mutex<HashSet<MessageId>>,
    pairs: Mutex<HashMap<Pair, Exchanges>>,
    /// Agents with held mail and the time the window lets it out.
    held: Mutex<HashMap<AgentId, OffsetDateTime>>,
    /// Loops the user has been told about.
    noticed: Mutex<HashSet<Pair>>,
}

impl LoopGuard {
    pub(super) fn mark_free(&self, id: MessageId) {
        lock(&self.free).insert(id);
    }

    pub(super) fn delivered(&self, id: MessageId) {
        lock(&self.free).remove(&id);
    }

    /// The other agent, when `message` is free mail between agents.
    pub(super) fn counted_sender(&self, message: &Message) -> Option<AgentId> {
        match message.from() {
            Sender::Agent { id } if lock(&self.free).contains(&message.id()) => Some(*id),
            _ => None,
        }
    }

    /// The exchanges of `pair` still inside the window.
    pub(super) fn exchanges(&self, pair: Pair, now: OffsetDateTime) -> Exchanges {
        let mut pairs = lock(&self.pairs);
        let entry = pairs.entry(pair).or_default();
        entry.at.retain(|at| *at > now - WINDOW);
        entry.clone()
    }

    /// Starts the count of `pair` again, after one of them worked.
    pub(super) fn reset(&self, pair: Pair) {
        lock(&self.pairs).remove(&pair);
        self.forget_notice(pair);
    }

    /// `true` the first time `pair` is reported as looping.
    pub(super) fn notice(&self, pair: Pair) -> bool {
        lock(&self.noticed).insert(pair)
    }

    pub(super) fn forget_notice(&self, pair: Pair) {
        lock(&self.noticed).remove(&pair);
    }

    pub(super) fn record(&self, pair: Pair, at: OffsetDateTime) {
        lock(&self.pairs).entry(pair).or_default().at.push(at);
    }

    /// Moves the point up to which the events of `pair` are known to hold no work.
    pub(super) fn checked(&self, pair: Pair, seen: [u64; 2]) {
        lock(&self.pairs).entry(pair).or_default().seen = seen;
    }

    /// Notes that `agent` has held mail. `true` when the hold starts now.
    pub(super) fn hold(&self, agent: AgentId, until: OffsetDateTime) -> bool {
        lock(&self.held).insert(agent, until).is_none()
    }

    pub(super) fn clear(&self, agent: AgentId) {
        lock(&self.held).remove(&agent);
    }

    pub(super) fn held_until(&self, agent: AgentId, now: OffsetDateTime) -> Option<OffsetDateTime> {
        lock(&self.held)
            .get(&agent)
            .copied()
            .filter(|until| *until > now)
    }

    pub(super) fn held_agents(&self) -> Vec<AgentId> {
        lock(&self.held).keys().copied().collect()
    }
}

impl Exchanges {
    pub(super) fn is_empty(&self) -> bool {
        self.at.is_empty()
    }

    /// When the pair is at `max`, the time the window has room again.
    pub(super) fn full_until(&self, max: u32) -> Option<OffsetDateTime> {
        let max = max as usize;
        if max == 0 || self.at.len() < max {
            return None;
        }
        self.at.get(self.at.len() - max).map(|at| *at + WINDOW)
    }
}

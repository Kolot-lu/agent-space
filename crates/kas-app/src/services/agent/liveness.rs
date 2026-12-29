//! Idle clock, per-agent locks and turn ends, shared by the service and its event sinks.

use super::lock;
use kas_domain::{Agent, AgentId, AgentStatus};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use time::OffsetDateTime;
use tokio::sync::watch;

/// When each agent last became idle (`Idle` or `WaitingLimit`), plus one async lock per agent.
///
/// The lock serializes "close the session" against "start / prompt the session", so a prompt
/// never lands on a session that a concurrent sleep is closing.
#[derive(Default)]
pub(crate) struct Liveness {
    idle_since: Mutex<HashMap<AgentId, OffsetDateTime>>,
    locks: Mutex<HashMap<AgentId, Arc<tokio::sync::Mutex<()>>>>,
    /// Turns a pause cancelled whose end is still to come. Dropping the sender wakes the
    /// waiters.
    cancelling: Mutex<HashMap<AgentId, watch::Sender<()>>>,
    /// Changes whenever the end of a turn has been handled.
    turn_ends: Mutex<HashMap<AgentId, watch::Sender<()>>>,
    deliveries: Mutex<HashMap<AgentId, Arc<tokio::sync::Mutex<()>>>>,
}

impl Liveness {
    /// Records a saved status: starts the idle clock on Idle/WaitingLimit (keeps an older
    /// start), clears it otherwise.
    pub(crate) fn observe(&self, agent: &Agent, now: OffsetDateTime) {
        let mut idle = lock(&self.idle_since);
        if counts_as_idle(agent.status()) {
            idle.entry(agent.id()).or_insert(now);
        } else {
            idle.remove(&agent.id());
        }
    }

    /// Snapshot of idle agents and since when.
    pub(crate) fn idle_since(&self) -> Vec<(AgentId, OffsetDateTime)> {
        lock(&self.idle_since)
            .iter()
            .map(|(id, at)| (*id, *at))
            .collect()
    }

    /// Notes that the running turn of `agent` is being cancelled.
    pub(crate) fn expect_cancelled_turn(&self, agent: AgentId) {
        lock(&self.cancelling).insert(agent, watch::channel(()).0);
    }

    /// Takes the end of a cancelled turn; `false` when none was expected.
    pub(crate) fn cancelled_turn_ended(&self, agent: AgentId) -> bool {
        lock(&self.cancelling).remove(&agent).is_some()
    }

    /// Changes (with an error) when the cancelled turn of `agent` ends; `None` when none is
    /// waited for.
    pub(crate) fn cancelled_turn(&self, agent: AgentId) -> Option<watch::Receiver<()>> {
        lock(&self.cancelling)
            .get(&agent)
            .map(watch::Sender::subscribe)
    }

    /// Changes each time the end of a turn of `agent` has been handled from now on.
    pub(crate) fn turn_ends(&self, agent: AgentId) -> watch::Receiver<()> {
        lock(&self.turn_ends)
            .entry(agent)
            .or_insert_with(|| watch::channel(()).0)
            .subscribe()
    }

    /// Notes that the end of a turn of `agent` has been handled.
    pub(crate) fn turn_ended(&self, agent: AgentId) {
        if let Some(ends) = lock(&self.turn_ends).get(&agent) {
            ends.send_replace(());
        }
    }

    /// Held while queued prompts of `agent` are sent, so that two senders do not send the
    /// same ones. Taken before the session lock, never inside it.
    pub(crate) fn delivery_lock(&self, agent: AgentId) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(lock(&self.deliveries).entry(agent).or_default())
    }

    /// The async session lock of `agent`.
    pub(crate) fn session_lock(&self, agent: AgentId) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(lock(&self.locks).entry(agent).or_default())
    }
}

fn counts_as_idle(status: &AgentStatus) -> bool {
    matches!(status, AgentStatus::Idle | AgentStatus::WaitingLimit { .. })
}

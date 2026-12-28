//! Idle clock, per-agent session locks and cancelled turns, shared by the service and its
//! event sinks.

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

    /// The async session lock of `agent`.
    pub(crate) fn session_lock(&self, agent: AgentId) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(lock(&self.locks).entry(agent).or_default())
    }
}

fn counts_as_idle(status: &AgentStatus) -> bool {
    matches!(status, AgentStatus::Idle | AgentStatus::WaitingLimit { .. })
}

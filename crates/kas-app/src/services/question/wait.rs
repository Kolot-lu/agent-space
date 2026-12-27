//! Blocking-wait registry: one waiter per question and asker.

use super::QuestionService;
use kas_domain::{AgentId, QuestionAnswer, QuestionId, QuestionStatus};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

/// Notice delivered to a live blocking waiter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum WaitNotice {
    /// The question was answered.
    Answer(QuestionAnswer),
    /// The question was cancelled or expired, or the waiter was taken off it.
    Closed(QuestionStatus),
}

pub(super) type Waiters = Mutex<HashMap<(QuestionId, AgentId), oneshot::Sender<WaitNotice>>>;

/// A registered blocking call. Dropping it, also with its future, removes the waiter.
pub(super) struct Waiting {
    pub(super) id: QuestionId,
    pub(super) notice: oneshot::Receiver<WaitNotice>,
    agent: AgentId,
    waiters: Arc<Waiters>,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        take_waiter(&self.waiters, self.id, self.agent);
    }
}

impl QuestionService {
    pub(super) fn register_waiter(&self, id: QuestionId, agent: AgentId) -> Waiting {
        let (tx, notice) = oneshot::channel();
        crate::services::lock(&self.waiters).insert((id, agent), tx);
        Waiting {
            id,
            notice,
            agent,
            waiters: Arc::clone(&self.waiters),
        }
    }

    /// Hands `notice` to a live waiter. `true` means the waiter received it.
    pub(super) fn notify_waiter(&self, id: QuestionId, agent: AgentId, notice: WaitNotice) -> bool {
        match take_waiter(&self.waiters, id, agent) {
            Some(tx) => tx.send(notice).is_ok(),
            None => false,
        }
    }
}

fn take_waiter(
    waiters: &Waiters,
    id: QuestionId,
    agent: AgentId,
) -> Option<oneshot::Sender<WaitNotice>> {
    crate::services::lock(waiters).remove(&(id, agent))
}

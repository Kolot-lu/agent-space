//! Blocking-wait registry for coordinator questions.

use super::QuestionService;
use kas_domain::{QuestionAnswer, QuestionId, QuestionStatus};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

/// Notice delivered to a live blocking waiter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum WaitNotice {
    /// The question was answered.
    Answer(QuestionAnswer),
    /// The question was cancelled or expired.
    Closed(QuestionStatus),
}

/// Removes a waiter when the blocking call ends, including when the future is dropped.
pub(super) struct WaitGuard {
    waiters: Arc<Mutex<HashMap<QuestionId, oneshot::Sender<WaitNotice>>>>,
    id: QuestionId,
}

impl Drop for WaitGuard {
    fn drop(&mut self) {
        take_waiter(&self.waiters, self.id);
    }
}

impl QuestionService {
    pub(super) fn register_waiter(&self, id: QuestionId) -> oneshot::Receiver<WaitNotice> {
        let (tx, rx) = oneshot::channel();
        crate::services::lock(&self.waiters).insert(id, tx);
        rx
    }

    pub(super) fn wait_guard(&self, id: QuestionId) -> WaitGuard {
        WaitGuard {
            waiters: Arc::clone(&self.waiters),
            id,
        }
    }

    /// Hands `notice` to a live waiter. `true` means the waiter received it.
    pub(super) fn notify_waiter(&self, id: QuestionId, notice: WaitNotice) -> bool {
        match take_waiter(&self.waiters, id) {
            Some(tx) => tx.send(notice).is_ok(),
            None => false,
        }
    }
}

fn take_waiter(
    waiters: &Mutex<HashMap<QuestionId, oneshot::Sender<WaitNotice>>>,
    id: QuestionId,
) -> Option<oneshot::Sender<WaitNotice>> {
    crate::services::lock(waiters).remove(&id)
}

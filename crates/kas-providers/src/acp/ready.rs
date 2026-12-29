//! The one answer a starting session gives its caller: ready, or why it never got there.

use crate::error::ProviderResult;
use agent_client_protocol::v1::schema::PromptCapabilities;
use kas_domain::SessionId;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::oneshot;

/// What the caller waits for.
pub(super) type Ready = ProviderResult<(SessionId, PromptCapabilities)>;

/// A send-once handle to the waiting caller, cheap to clone.
///
/// The connection task fails in many places before the session is ready (initialize, the
/// transport closing, `session/new` refused). Each path may answer, and the task answers with the
/// error it ended on when none did, so the caller never sees only a dropped channel.
#[derive(Clone)]
pub(super) struct ReadySlot(Arc<Mutex<Option<oneshot::Sender<Ready>>>>);

impl ReadySlot {
    pub(super) fn new(tx: oneshot::Sender<Ready>) -> Self {
        Self(Arc::new(Mutex::new(Some(tx))))
    }

    /// Answers the caller once. `false` when it was already answered or nobody waits any more.
    pub(super) fn send(&self, answer: Ready) -> bool {
        let tx = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        tx.is_some_and(|tx| tx.send(answer).is_ok())
    }
}

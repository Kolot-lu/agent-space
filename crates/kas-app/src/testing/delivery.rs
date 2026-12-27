//! Recording [`MessageDeliverer`] for tests.

use crate::ports::MessageDeliverer;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::AgentId;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Records every `(agent, body)` passed to [`MessageDeliverer::deliver_inbox_prompt`].
#[derive(Default)]
pub struct RecordingDeliverer {
    calls: Mutex<Vec<(AgentId, String)>>,
    fail_next: AtomicBool,
    notices: Mutex<Vec<(AgentId, String, bool)>>,
}

impl RecordingDeliverer {
    /// Creates an empty recorder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Snapshot of recorded deliveries in call order.
    #[must_use]
    pub fn recorded(&self) -> Vec<(AgentId, String)> {
        lock(&self.calls).clone()
    }

    /// Snapshot of posted notes as `(agent, body, wake)`.
    #[must_use]
    pub fn notices(&self) -> Vec<(AgentId, String, bool)> {
        lock(&self.notices).clone()
    }

    /// Makes the next [`MessageDeliverer::deliver_inbox_prompt`] call fail once.
    pub fn fail_next(&self) {
        self.fail_next.store(true, Ordering::SeqCst);
    }
}

#[async_trait::async_trait]
impl MessageDeliverer for RecordingDeliverer {
    async fn deliver_inbox_prompt(&self, agent: AgentId, body: String) -> AppResult<()> {
        if self.fail_next.swap(false, Ordering::SeqCst) {
            return Err(AppError::Runtime(
                "recording deliverer failed on purpose".to_owned(),
            ));
        }
        lock(&self.calls).push((agent, body));
        Ok(())
    }

    async fn post_notice(&self, agent: AgentId, body: String, wake: bool) -> AppResult<()> {
        if self.fail_next.swap(false, Ordering::SeqCst) {
            return Err(AppError::Runtime(
                "recording deliverer failed on purpose".to_owned(),
            ));
        }
        lock(&self.notices).push((agent, body, wake));
        Ok(())
    }
}

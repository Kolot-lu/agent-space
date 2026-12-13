//! Recording [`MessageDeliverer`] for tests.

use crate::AppResult;
use crate::ports::MessageDeliverer;
use crate::testing::util::lock;
use kas_domain::AgentId;
use std::sync::Mutex;

/// Records every `(agent, body)` passed to [`MessageDeliverer::deliver_inbox_prompt`].
#[derive(Default)]
pub struct RecordingDeliverer {
    calls: Mutex<Vec<(AgentId, String)>>,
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
}

#[async_trait::async_trait]
impl MessageDeliverer for RecordingDeliverer {
    async fn deliver_inbox_prompt(&self, agent: AgentId, body: String) -> AppResult<()> {
        lock(&self.calls).push((agent, body));
        Ok(())
    }
}

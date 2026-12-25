//! In-memory [`PromptQueueRepo`](crate::ports::PromptQueueRepo).

use crate::AppResult;
use crate::ports::PromptQueueRepo;
use crate::testing::util::lock;
use kas_domain::{AgentId, QueuedPrompt, QueuedPromptId};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// In-memory queued prompts keyed by id.
#[derive(Default)]
pub struct InMemoryPromptQueueRepo {
    rows: Mutex<BTreeMap<QueuedPromptId, QueuedPrompt>>,
}

impl InMemoryPromptQueueRepo {
    /// Empty queue store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl PromptQueueRepo for InMemoryPromptQueueRepo {
    async fn list(&self, agent: AgentId) -> AppResult<Vec<QueuedPrompt>> {
        let mut items: Vec<QueuedPrompt> = lock(&self.rows)
            .values()
            .filter(|prompt| prompt.agent() == agent)
            .cloned()
            .collect();
        items.sort_by_key(|prompt| (prompt.created_at(), prompt.id()));
        Ok(items)
    }

    async fn get(&self, id: QueuedPromptId) -> AppResult<Option<QueuedPrompt>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn save(&self, prompt: &QueuedPrompt) -> AppResult<()> {
        lock(&self.rows).insert(prompt.id(), prompt.clone());
        Ok(())
    }

    async fn remove(&self, ids: &[QueuedPromptId]) -> AppResult<()> {
        let mut rows = lock(&self.rows);
        for id in ids {
            rows.remove(id);
        }
        Ok(())
    }
}

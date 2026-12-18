//! In-memory [`LimitTimerRepo`](crate::ports::LimitTimerRepo).

use crate::AppResult;
use crate::ports::{LimitState, LimitTimerRepo};
use crate::testing::util::lock;
use kas_domain::ProviderId;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// In-memory limit timer store keyed by provider id.
#[derive(Default)]
pub struct InMemoryLimitTimerRepo {
    rows: Mutex<BTreeMap<String, LimitState>>,
}

impl InMemoryLimitTimerRepo {
    /// Empty timer store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl LimitTimerRepo for InMemoryLimitTimerRepo {
    async fn list(&self) -> AppResult<Vec<LimitState>> {
        Ok(lock(&self.rows).values().cloned().collect())
    }

    async fn get(&self, provider: &ProviderId) -> AppResult<Option<LimitState>> {
        Ok(lock(&self.rows).get(provider.as_str()).cloned())
    }

    async fn save(&self, state: &LimitState) -> AppResult<()> {
        lock(&self.rows).insert(state.provider.to_string(), state.clone());
        Ok(())
    }

    async fn delete(&self, provider: &ProviderId) -> AppResult<()> {
        lock(&self.rows).remove(provider.as_str());
        Ok(())
    }
}

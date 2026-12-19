//! In-memory [`AccountUsageRepo`](crate::ports::AccountUsageRepo).

use crate::AppResult;
use crate::ports::AccountUsageRepo;
use crate::testing::util::lock;
use kas_domain::AccountUsage;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// In-memory account-usage store keyed by provider id.
#[derive(Default)]
pub struct InMemoryAccountUsageRepo {
    rows: Mutex<BTreeMap<String, AccountUsage>>,
}

impl InMemoryAccountUsageRepo {
    /// Empty usage store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl AccountUsageRepo for InMemoryAccountUsageRepo {
    async fn save(&self, usage: &AccountUsage) -> AppResult<()> {
        lock(&self.rows).insert(usage.provider.to_string(), usage.clone());
        Ok(())
    }

    async fn list(&self) -> AppResult<Vec<AccountUsage>> {
        Ok(lock(&self.rows).values().cloned().collect())
    }
}

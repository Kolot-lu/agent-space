//! In-memory [`SecretRepo`].

use crate::AppResult;
use crate::ports::SecretRepo;
use crate::testing::util::lock;
use kas_domain::{ProjectId, Secret, SecretId, SecretUse};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory secret metadata store.
#[derive(Default)]
pub struct FakeSecretRepo {
    rows: Mutex<HashMap<SecretId, Secret>>,
    uses: Mutex<Vec<SecretUse>>,
}

impl FakeSecretRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops every secret of `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.rows).retain(|_, secret| secret.project() != project);
        lock(&self.uses).retain(|used| used.project() != project);
    }
}

#[async_trait::async_trait]
impl SecretRepo for FakeSecretRepo {
    async fn save(&self, secret: &Secret) -> AppResult<()> {
        lock(&self.rows).insert(secret.id(), secret.clone());
        Ok(())
    }

    async fn get(&self, id: SecretId) -> AppResult<Option<Secret>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Secret>> {
        let mut items: Vec<Secret> = lock(&self.rows)
            .values()
            .filter(|secret| secret.project() == project)
            .cloned()
            .collect();
        items.sort_by(|left, right| {
            left.name()
                .cmp(right.name())
                .then_with(|| left.env().cmp(right.env()))
        });
        Ok(items)
    }

    async fn delete(&self, id: SecretId) -> AppResult<()> {
        lock(&self.rows).remove(&id);
        Ok(())
    }

    async fn record_use(&self, used: &SecretUse) -> AppResult<()> {
        lock(&self.uses).push(used.clone());
        Ok(())
    }

    async fn list_uses(&self, project: ProjectId, limit: usize) -> AppResult<Vec<SecretUse>> {
        let mut items: Vec<SecretUse> = lock(&self.uses)
            .iter()
            .filter(|used| used.project() == project)
            .cloned()
            .collect();
        items.sort_by_key(|used| std::cmp::Reverse(used.at()));
        items.truncate(limit);
        Ok(items)
    }
}

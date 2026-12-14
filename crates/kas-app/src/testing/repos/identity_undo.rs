//! In-memory [`ProjectIdentityUndoRepo`](crate::ports::ProjectIdentityUndoRepo).

use super::table::Table;
use crate::AppResult;
use crate::ports::ProjectIdentityUndoRepo;
use crate::testing::util::lock;
use kas_domain::ProjectId;
use kas_domain::ProjectIdentity;
use std::sync::Mutex;

/// In-memory one-step identity undo store.
#[derive(Default)]
pub struct InMemoryIdentityUndoRepo {
    table: Mutex<Table<ProjectId, ProjectIdentity>>,
}

impl InMemoryIdentityUndoRepo {
    /// Empty undo store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl ProjectIdentityUndoRepo for InMemoryIdentityUndoRepo {
    async fn save(&self, project: ProjectId, previous: &ProjectIdentity) -> AppResult<()> {
        lock(&self.table).upsert(project, previous.clone());
        Ok(())
    }

    async fn take(&self, project: ProjectId) -> AppResult<Option<ProjectIdentity>> {
        Ok(lock(&self.table).remove(&project))
    }

    async fn clear(&self, project: ProjectId) -> AppResult<()> {
        lock(&self.table).remove(&project);
        Ok(())
    }
}

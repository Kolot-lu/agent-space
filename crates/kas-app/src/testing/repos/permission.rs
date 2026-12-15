//! In-memory [`PermissionRepo`].

use super::table::Table;
use crate::AppResult;
use crate::ports::PermissionRepo;
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{AgentId, PermissionRequest, PermissionRequestId, PermissionStatus};
use std::sync::Mutex;

/// In-memory [`PermissionRepo`].
#[derive(Default)]
pub struct InMemoryPermissionRepo {
    table: Mutex<Table<PermissionRequestId, PermissionRequest>>,
}

impl InMemoryPermissionRepo {
    /// Empty permission store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes permission requests whose agent is in `agents`.
    pub fn delete_for_agents(&self, agents: &[AgentId]) {
        let mut table = lock(&self.table);
        let ids: Vec<PermissionRequestId> = table
            .values()
            .filter(|request| agents.contains(&request.agent_id()))
            .map(PermissionRequest::id)
            .collect();
        for id in ids {
            table.remove(&id);
        }
    }
}

#[async_trait::async_trait]
impl PermissionRepo for InMemoryPermissionRepo {
    async fn get(&self, id: PermissionRequestId) -> AppResult<Option<PermissionRequest>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn save(&self, request: &PermissionRequest) -> AppResult<()> {
        lock(&self.table).upsert(request.id(), request.clone());
        Ok(())
    }

    async fn list_pending(&self, agents: &[AgentId]) -> AppResult<Vec<PermissionRequest>> {
        let table = lock(&self.table);
        let mut pending: Vec<PermissionRequest> = table
            .values()
            .filter(|request| {
                matches!(request.status(), PermissionStatus::Pending)
                    && agents.contains(&request.agent_id())
            })
            .cloned()
            .collect();
        sort_by_created_then_id(
            &mut pending,
            PermissionRequest::created_at,
            PermissionRequest::id,
        );
        Ok(pending)
    }
}

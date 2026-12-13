//! In-memory [`ProjectRepo`].

use super::table::{Table, not_found};
use crate::AppResult;
use crate::ports::ProjectRepo;
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{Project, ProjectId};
use std::sync::Mutex;

/// In-memory [`ProjectRepo`].
#[derive(Default)]
pub struct InMemoryProjectRepo {
    table: Mutex<Table<ProjectId, Project>>,
}

impl InMemoryProjectRepo {
    /// Empty project store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl ProjectRepo for InMemoryProjectRepo {
    async fn get(&self, id: ProjectId) -> AppResult<Option<Project>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn list(&self) -> AppResult<Vec<Project>> {
        let table = lock(&self.table);
        let mut projects: Vec<Project> = table.values().cloned().collect();
        sort_by_created_then_id(&mut projects, Project::created_at, Project::id);
        Ok(projects)
    }

    async fn save(&self, project: &Project) -> AppResult<()> {
        lock(&self.table).upsert(project.id(), project.clone());
        Ok(())
    }

    async fn delete(&self, id: ProjectId) -> AppResult<()> {
        lock(&self.table)
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| not_found("project", &id))
    }
}

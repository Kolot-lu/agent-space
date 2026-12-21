//! In-memory [`TaskRepo`].

use super::table::{Table, not_found};
use crate::AppResult;
use crate::ports::TaskRepo;
use crate::testing::util::lock;
use kas_domain::{ProjectId, Task, TaskId};
use std::sync::Mutex;

/// In-memory [`TaskRepo`].
#[derive(Default)]
pub struct InMemoryTaskRepo {
    table: Mutex<Table<TaskId, Task>>,
}

impl InMemoryTaskRepo {
    /// Empty task store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Task ids belonging to `project`.
    #[must_use]
    pub fn ids_by_project(&self, project: ProjectId) -> Vec<TaskId> {
        lock(&self.table)
            .values()
            .filter(|task| task.project_id() == project)
            .map(Task::id)
            .collect()
    }

    /// Removes every task for `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        let ids = self.ids_by_project(project);
        let mut table = lock(&self.table);
        for id in ids {
            table.remove(&id);
        }
    }
}

#[async_trait::async_trait]
impl TaskRepo for InMemoryTaskRepo {
    async fn get(&self, id: TaskId) -> AppResult<Option<Task>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Task>> {
        let table = lock(&self.table);
        let mut tasks: Vec<Task> = table
            .values()
            .filter(|task| task.project_id() == project)
            .cloned()
            .collect();
        tasks.sort_by_key(Task::id);
        Ok(tasks)
    }

    async fn save(&self, task: &Task) -> AppResult<()> {
        lock(&self.table).upsert(task.id(), task.clone());
        Ok(())
    }

    async fn delete(&self, id: TaskId) -> AppResult<()> {
        lock(&self.table)
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| not_found("task", &id))
    }
}

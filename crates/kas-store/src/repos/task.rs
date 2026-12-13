//! SQLite [`TaskRepo`](kas_app::TaskRepo).

use crate::codec::to_json;
use crate::db::Db;
use crate::repos::{
    blocking, decode_optional_payload, delete_by_id, execute_unit, get_payload_by_id,
    query_payloads,
};
use kas_app::{AppResult, TaskRepo};
use kas_domain::{ProjectId, Task, TaskId};
use rusqlite::params;

/// SQLite-backed task repository.
#[derive(Clone)]
pub struct SqliteTaskRepo {
    db: Db,
}

impl SqliteTaskRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl TaskRepo for SqliteTaskRepo {
    async fn get(&self, id: TaskId) -> AppResult<Option<Task>> {
        blocking(&self.db, move |conn| {
            let payload = get_payload_by_id(conn, "tasks", &id.to_string())?;
            decode_optional_payload(payload)
        })
        .await
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Task>> {
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM tasks WHERE project_id = ?1 ORDER BY id ASC",
                params![project.to_string()],
            )
        })
        .await
    }

    async fn save(&self, task: &Task) -> AppResult<()> {
        let task = task.clone();
        blocking(&self.db, move |conn| {
            let payload = to_json(&task)?;
            execute_unit(
                conn,
                "INSERT INTO tasks (id, project_id, payload) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                   project_id = excluded.project_id,
                   payload = excluded.payload",
                params![
                    task.id().to_string(),
                    task.project_id().to_string(),
                    payload
                ],
            )
        })
        .await
    }

    async fn delete(&self, id: TaskId) -> AppResult<()> {
        blocking(&self.db, move |conn| {
            delete_by_id(conn, "tasks", "task", &id.to_string())
        })
        .await
    }
}

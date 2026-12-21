//! SQLite [`ReviewRepo`](kas_app::ports::ReviewRepo).

use crate::codec::{time_to_nanos, to_json};
use crate::db::Db;
use crate::repos::{
    blocking, decode_optional_payload, execute_unit, get_payload_by_id, query_payloads,
};
use kas_app::ports::ReviewRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{ProjectId, ReviewId, TaskId, TaskReviewRecord};
use rusqlite::params;

/// SQLite-backed review store.
#[derive(Clone)]
pub struct SqliteReviewRepo {
    db: Db,
}

impl SqliteReviewRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }

    async fn first_row(
        &self,
        key: String,
        sql: &'static str,
    ) -> AppResult<Option<TaskReviewRecord>> {
        blocking(&self.db, move |conn| {
            let rows = query_payloads(conn, sql, params![key])?;
            Ok(rows.into_iter().next())
        })
        .await
    }
}

#[async_trait::async_trait]
impl ReviewRepo for SqliteReviewRepo {
    async fn save(&self, record: &TaskReviewRecord) -> AppResult<()> {
        let id = record.id().to_string();
        let project = record.project().to_string();
        let task = record.task().to_string();
        let author = record.author().to_string();
        let state = record.state().name().to_owned();
        let payload = to_json(record).map_err(AppError::from)?;
        let requested_at = time_to_nanos(record.requested_at()).map_err(AppError::from)?;
        let finished_at = record
            .finished_at()
            .map(time_to_nanos)
            .transpose()
            .map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO task_reviews (
                    id, project_id, task_id, author, state, payload, requested_at, finished_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    task_id = excluded.task_id,
                    author = excluded.author,
                    state = excluded.state,
                    payload = excluded.payload,
                    requested_at = excluded.requested_at,
                    finished_at = excluded.finished_at",
                params![
                    id,
                    project,
                    task,
                    author,
                    state,
                    payload,
                    requested_at,
                    finished_at
                ],
            )
        })
        .await
    }

    async fn get(&self, id: ReviewId) -> AppResult<Option<TaskReviewRecord>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            decode_optional_payload(get_payload_by_id(conn, "task_reviews", &key)?)
        })
        .await
    }

    async fn latest_for_task(&self, task: TaskId) -> AppResult<Option<TaskReviewRecord>> {
        self.first_row(
            task.to_string(),
            "SELECT payload FROM task_reviews WHERE task_id = ?1
             ORDER BY requested_at DESC, id DESC LIMIT 1",
        )
        .await
    }

    async fn next_pending(&self, project: ProjectId) -> AppResult<Option<TaskReviewRecord>> {
        self.first_row(
            project.to_string(),
            "SELECT payload FROM task_reviews
             WHERE project_id = ?1 AND state = 'pending'
             ORDER BY requested_at ASC, id ASC LIMIT 1",
        )
        .await
    }

    async fn running(&self, project: ProjectId) -> AppResult<Option<TaskReviewRecord>> {
        self.first_row(
            project.to_string(),
            "SELECT payload FROM task_reviews
             WHERE project_id = ?1 AND state = 'running'
             ORDER BY requested_at ASC, id ASC LIMIT 1",
        )
        .await
    }

    async fn list_for_task(&self, task: TaskId) -> AppResult<Vec<TaskReviewRecord>> {
        let key = task.to_string();
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM task_reviews WHERE task_id = ?1
                 ORDER BY requested_at ASC, id ASC",
                params![key],
            )
        })
        .await
    }
}

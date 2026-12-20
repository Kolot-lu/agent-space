//! SQLite [`ReportRepo`](kas_app::ports::ReportRepo) and [`FeedRepo`](kas_app::ports::FeedRepo).

use crate::codec::{from_json, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, query_payloads, sql_limit};
use kas_app::ports::{FeedRepo, ReportRepo};
use kas_app::{AppError, AppResult};
use kas_domain::{AgentId, FeedEntry, FeedEntryId, ProjectId, Report, ReportId, TaskId};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed report store.
#[derive(Clone)]
pub struct SqliteReportRepo {
    db: Db,
}

impl SqliteReportRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

/// SQLite-backed project feed.
#[derive(Clone)]
pub struct SqliteFeedRepo {
    db: Db,
}

impl SqliteFeedRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl ReportRepo for SqliteReportRepo {
    async fn save(&self, report: &Report) -> AppResult<()> {
        let id = report.id().to_string();
        let project = report.project().to_string();
        let task = report.task().map(|id| id.to_string());
        let created_at = time_to_nanos(report.created_at()).map_err(AppError::from)?;
        let payload = to_json(report).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            crate::repos::execute_unit(
                conn,
                "INSERT INTO reports (id, project_id, task_id, created_at, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    task_id = excluded.task_id,
                    created_at = excluded.created_at,
                    payload = excluded.payload",
                params![id, project, task, created_at, payload],
            )
        })
        .await
    }

    async fn get(&self, id: ReportId) -> AppResult<Option<Report>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            let payload = conn
                .query_row(
                    "SELECT payload FROM reports WHERE id = ?1",
                    params![key],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(StoreError::from)?;
            match payload {
                None => Ok(None),
                Some(json) => from_json(&json).map(Some).map_err(AppError::from),
            }
        })
        .await
    }

    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Report>> {
        let project = project.to_string();
        let limit = sql_limit(limit);
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM reports
                 WHERE project_id = ?1
                 ORDER BY created_at DESC, id DESC
                 LIMIT ?2",
                params![project, limit],
            )
        })
        .await
    }

    async fn list_by_task(&self, task: TaskId) -> AppResult<Vec<Report>> {
        let task = task.to_string();
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM reports
                 WHERE task_id = ?1
                 ORDER BY created_at ASC, id ASC",
                params![task],
            )
        })
        .await
    }

    async fn latest_by_agent(&self, agent: AgentId) -> AppResult<Option<Report>> {
        let agent = agent.to_string();
        blocking(&self.db, move |conn| {
            let mut rows: Vec<Report> = query_payloads(
                conn,
                "SELECT payload FROM reports
                 WHERE json_extract(payload, '$.agent') = ?1
                 ORDER BY created_at DESC, id DESC
                 LIMIT 1",
                params![agent],
            )?;
            Ok(rows.pop())
        })
        .await
    }
}

#[async_trait::async_trait]
impl FeedRepo for SqliteFeedRepo {
    async fn append(&self, entry: &FeedEntry) -> AppResult<()> {
        let id = entry.id().to_string();
        let project = entry.project().to_string();
        let at = time_to_nanos(entry.at()).map_err(AppError::from)?;
        let payload = to_json(entry).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            crate::repos::execute_unit(
                conn,
                "INSERT INTO feed_entries (id, project_id, at, payload)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, project, at, payload],
            )
        })
        .await
    }

    async fn list(
        &self,
        project: ProjectId,
        before: Option<FeedEntryId>,
        limit: usize,
    ) -> AppResult<Vec<FeedEntry>> {
        let project = project.to_string();
        let before = before.map(|id| id.to_string());
        let limit = sql_limit(limit);
        blocking(&self.db, move |conn| {
            if let Some(before) = before {
                let Some((at, id)) = feed_cursor(conn, &before, &project)? else {
                    return Ok(Vec::new());
                };
                return query_payloads(
                    conn,
                    "SELECT payload FROM feed_entries
                     WHERE project_id = ?1
                       AND (at < ?2 OR (at = ?2 AND id < ?3))
                     ORDER BY at DESC, id DESC
                     LIMIT ?4",
                    params![project, at, id, limit],
                );
            }
            query_payloads(
                conn,
                "SELECT payload FROM feed_entries
                 WHERE project_id = ?1
                 ORDER BY at DESC, id DESC
                 LIMIT ?2",
                params![project, limit],
            )
        })
        .await
    }
}

fn feed_cursor(
    conn: &rusqlite::Connection,
    before: &str,
    project: &str,
) -> AppResult<Option<(i64, String)>> {
    conn.query_row(
        "SELECT at, id FROM feed_entries WHERE id = ?1 AND project_id = ?2",
        params![before, project],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .map_err(|err| AppError::from(StoreError::from(err)))
}

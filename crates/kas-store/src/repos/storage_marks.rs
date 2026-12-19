//! SQLite [`StorageMarks`](kas_app::StorageMarks).

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{AppResult, StorageMarks};
use kas_domain::{AgentId, ProjectId, StorageMark};
use rusqlite::params;
use time::OffsetDateTime;

/// SQLite-backed storage marks.
#[derive(Clone)]
pub struct SqliteStorageMarks {
    db: Db,
}

impl SqliteStorageMarks {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl StorageMarks for SqliteStorageMarks {
    async fn get_all(&self, project: ProjectId) -> AppResult<Vec<StorageMark>> {
        let project_id = project.to_string();
        blocking(&self.db, move |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT rel_path, auto_since, approval_requested_by
                     FROM storage_marks WHERE project_id = ?1 ORDER BY rel_path",
                )
                .map_err(StoreError::from)?;
            let rows = stmt
                .query_map(params![project_id], map_mark)
                .map_err(StoreError::from)?;
            collect_rows(rows)
        })
        .await
    }

    async fn set_auto_since(
        &self,
        project: ProjectId,
        rel_path: &str,
        since: OffsetDateTime,
    ) -> AppResult<()> {
        let project_id = project.to_string();
        let rel_path = rel_path.to_owned();
        let since = encode_time(since);
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO storage_marks (project_id, rel_path, auto_since, approval_requested_by)
                 VALUES (?1, ?2, ?3, NULL)
                 ON CONFLICT(project_id, rel_path) DO UPDATE SET
                    auto_since = COALESCE(storage_marks.auto_since, excluded.auto_since)",
                params![project_id, rel_path, since],
            )
        })
        .await
    }

    async fn clear_auto_since(&self, project: ProjectId, rel_path: &str) -> AppResult<()> {
        self.apply_path(
            project,
            rel_path,
            "UPDATE storage_marks SET auto_since = NULL
             WHERE project_id = ?1 AND rel_path = ?2",
        )
        .await
    }

    async fn request_approval(
        &self,
        project: ProjectId,
        rel_path: &str,
        agent: AgentId,
    ) -> AppResult<()> {
        let project_id = project.to_string();
        let rel_path = rel_path.to_owned();
        let agent = agent.to_string();
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO storage_marks (project_id, rel_path, auto_since, approval_requested_by)
                 VALUES (?1, ?2, NULL, ?3)
                 ON CONFLICT(project_id, rel_path) DO UPDATE SET
                    approval_requested_by = excluded.approval_requested_by",
                params![project_id, rel_path, agent],
            )
        })
        .await
    }

    async fn clear_approval(&self, project: ProjectId, rel_path: &str) -> AppResult<()> {
        self.apply_path(
            project,
            rel_path,
            "UPDATE storage_marks SET approval_requested_by = NULL
             WHERE project_id = ?1 AND rel_path = ?2",
        )
        .await
    }

    async fn remove(&self, project: ProjectId, rel_path: &str) -> AppResult<()> {
        self.apply_path(
            project,
            rel_path,
            "DELETE FROM storage_marks WHERE project_id = ?1 AND rel_path = ?2",
        )
        .await
    }
}

impl SqliteStorageMarks {
    async fn apply_path(
        &self,
        project: ProjectId,
        rel_path: &str,
        sql: &'static str,
    ) -> AppResult<()> {
        let project_id = project.to_string();
        let rel_path = rel_path.to_owned();
        blocking(&self.db, move |conn| {
            execute_unit(conn, sql, params![project_id, rel_path])
        })
        .await
    }
}

fn map_mark(row: &rusqlite::Row<'_>) -> rusqlite::Result<StorageMark> {
    let rel_path: String = row.get(0)?;
    let auto_since: Option<String> = row.get(1)?;
    let approval: Option<String> = row.get(2)?;
    let auto_since = auto_since
        .map(|text| parse_time(&text))
        .transpose()
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))?;
    let approval_requested_by = approval
        .map(|text| {
            text.parse::<AgentId>()
                .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))
        })
        .transpose()?;
    Ok(StorageMark {
        rel_path,
        auto_since,
        approval_requested_by,
    })
}

fn encode_time(at: OffsetDateTime) -> String {
    at.unix_timestamp_nanos().to_string()
}

fn parse_time(text: &str) -> Result<OffsetDateTime, StoreError> {
    let nanos: i128 = text
        .parse()
        .map_err(|err| StoreError::Internal(format!("invalid storage mark timestamp: {err}")))?;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .map_err(|err| StoreError::Internal(format!("invalid storage mark nanos: {err}")))
}

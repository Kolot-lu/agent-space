//! SQLite [`MergeQueueRepo`](kas_app::ports::MergeQueueRepo).

use crate::codec::{from_json, nanos_to_time, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit, query_mapped};
use kas_app::{AppError, AppResult, ports::MergeQueueRepo};
use kas_domain::{
    MergeEntry, MergeEntryId, MergeStep, NewMergeEntry, ProjectId, RepoId, RestoreMergeEntry,
    TaskId,
};
use rusqlite::OptionalExtension;
use rusqlite::params;
use std::str::FromStr;
use time::OffsetDateTime;

const COLS: &str = "id, project_id, task_id, repo_id, repo_name, branch, target, step, attempts, queued_at, updated_at";

/// SQLite-backed merge-queue store.
#[derive(Clone)]
pub struct SqliteMergeQueueRepo {
    db: Db,
}

impl SqliteMergeQueueRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

struct StoredRow {
    id: String,
    project_id: String,
    task_id: String,
    repo_id: String,
    repo_name: String,
    branch: String,
    target: String,
    step: String,
    attempts: i64,
    queued_at: i64,
    updated_at: i64,
}

fn row_from(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredRow> {
    Ok(StoredRow {
        id: row.get(0)?,
        project_id: row.get(1)?,
        task_id: row.get(2)?,
        repo_id: row.get(3)?,
        repo_name: row.get(4)?,
        branch: row.get(5)?,
        target: row.get(6)?,
        step: row.get(7)?,
        attempts: row.get(8)?,
        queued_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

fn parse_id<T: FromStr>(value: &str, field: &'static str) -> AppResult<T> {
    value
        .parse()
        .map_err(|_| AppError::Storage(format!("invalid {field}")))
}

fn decode_row(row: StoredRow) -> AppResult<MergeEntry> {
    let step: MergeStep = from_json(&row.step).map_err(AppError::from)?;
    let attempts = u32::try_from(row.attempts)
        .map_err(|_| AppError::Storage("merge attempts out of range".into()))?;
    MergeEntry::restore(RestoreMergeEntry {
        new: NewMergeEntry {
            id: parse_id(&row.id, "merge entry id")?,
            project: parse_id(&row.project_id, "project id")?,
            task: parse_id::<TaskId>(&row.task_id, "task id")?,
            repo: parse_id::<RepoId>(&row.repo_id, "repo id")?,
            repo_name: row.repo_name,
            branch: row.branch,
            target: row.target,
            now: nanos_to_time(row.queued_at).map_err(AppError::from)?,
        },
        step,
        attempts,
        queued_at: nanos_to_time(row.queued_at).map_err(AppError::from)?,
        updated_at: nanos_to_time(row.updated_at).map_err(AppError::from)?,
    })
    .map_err(AppError::from)
}

fn encode(entry: &MergeEntry) -> AppResult<Encoded> {
    Ok(Encoded {
        id: entry.id().to_string(),
        project: entry.project().to_string(),
        task: entry.task().to_string(),
        repo: entry.repo().to_string(),
        repo_name: entry.repo_name().to_owned(),
        branch: entry.branch().to_owned(),
        target: entry.target().to_owned(),
        step: to_json(entry.step()).map_err(AppError::from)?,
        attempts: i64::from(entry.attempts()),
        queued_at: time_to_nanos(entry.queued_at()).map_err(AppError::from)?,
        updated_at: time_to_nanos(entry.updated_at()).map_err(AppError::from)?,
    })
}

struct Encoded {
    id: String,
    project: String,
    task: String,
    repo: String,
    repo_name: String,
    branch: String,
    target: String,
    step: String,
    attempts: i64,
    queued_at: i64,
    updated_at: i64,
}

fn map_rows(rows: Vec<StoredRow>) -> AppResult<Vec<MergeEntry>> {
    rows.into_iter().map(decode_row).collect()
}

fn row_params(row: &Encoded) -> [&dyn rusqlite::ToSql; 11] {
    [
        &row.id,
        &row.project,
        &row.task,
        &row.repo,
        &row.repo_name,
        &row.branch,
        &row.target,
        &row.step,
        &row.attempts,
        &row.queued_at,
        &row.updated_at,
    ]
}

#[async_trait::async_trait]
impl MergeQueueRepo for SqliteMergeQueueRepo {
    async fn insert(&self, entry: &MergeEntry) -> AppResult<()> {
        let row = encode(entry)?;
        blocking(&self.db, move |conn| {
            let exists: bool = conn
                .query_row(
                    "SELECT 1 FROM merge_entries WHERE id = ?1",
                    params![row.id],
                    |_| Ok(true),
                )
                .optional()
                .map_err(StoreError::from)?
                .unwrap_or(false);
            if exists {
                return Err(AppError::AlreadyExists {
                    entity: "merge_entry",
                    id: row.id,
                });
            }
            execute_unit(
                conn,
                "INSERT INTO merge_entries (
                    id, project_id, task_id, repo_id, repo_name, branch, target,
                    step, attempts, queued_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                row_params(&row),
            )
        })
        .await
    }

    async fn update(&self, entry: &MergeEntry) -> AppResult<()> {
        let row = encode(entry)?;
        blocking(&self.db, move |conn| {
            let changed = conn
                .execute(
                    "UPDATE merge_entries SET
                        project_id = ?2, task_id = ?3, repo_id = ?4, repo_name = ?5,
                        branch = ?6, target = ?7, step = ?8, attempts = ?9,
                        queued_at = ?10, updated_at = ?11
                     WHERE id = ?1",
                    row_params(&row),
                )
                .map_err(StoreError::from)?;
            if changed == 0 {
                return Err(AppError::NotFound {
                    entity: "merge_entry",
                    id: row.id,
                });
            }
            Ok(())
        })
        .await
    }

    async fn get(&self, id: MergeEntryId) -> AppResult<Option<MergeEntry>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            let sql = format!("SELECT {COLS} FROM merge_entries WHERE id = ?1");
            let found = conn
                .query_row(&sql, params![key], row_from)
                .optional()
                .map_err(StoreError::from)?;
            found.map(decode_row).transpose()
        })
        .await
    }

    async fn list_project(&self, project: ProjectId) -> AppResult<Vec<MergeEntry>> {
        let key = project.to_string();
        blocking(&self.db, move |conn| {
            let sql = format!(
                "SELECT {COLS} FROM merge_entries WHERE project_id = ?1
                 ORDER BY queued_at ASC, id ASC"
            );
            map_rows(query_mapped(conn, &sql, params![key], row_from)?)
        })
        .await
    }

    async fn list_active(&self) -> AppResult<Vec<MergeEntry>> {
        blocking(&self.db, move |conn| {
            let sql = format!("SELECT {COLS} FROM merge_entries ORDER BY queued_at ASC, id ASC");
            let rows = map_rows(query_mapped(conn, &sql, [], row_from)?)?;
            Ok(rows
                .into_iter()
                .filter(|entry| !entry.step().is_final())
                .collect())
        })
        .await
    }

    async fn delete_finished_before(&self, cutoff: OffsetDateTime) -> AppResult<u32> {
        let cutoff = time_to_nanos(cutoff).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            let sql = format!("SELECT {COLS} FROM merge_entries WHERE updated_at < ?1");
            let rows = map_rows(query_mapped(conn, &sql, params![cutoff], row_from)?)?;
            let mut deleted = 0_u32;
            for entry in rows {
                if entry.step().is_final() {
                    execute_unit(
                        conn,
                        "DELETE FROM merge_entries WHERE id = ?1",
                        params![entry.id().to_string()],
                    )?;
                    deleted = deleted.saturating_add(1);
                }
            }
            Ok(deleted)
        })
        .await
    }
}

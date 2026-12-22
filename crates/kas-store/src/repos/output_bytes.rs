//! SQLite [`OutputBytesRepo`](kas_app::ports::OutputBytesRepo).

use crate::codec::time_to_nanos;
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::ports::{OutputBytes, OutputBytesFilter, OutputBytesRepo, OutputRunRef};
use kas_app::{AppError, AppResult};
use rusqlite::params;

const SET_RAW_SQL: &str = "INSERT INTO command_output_bytes (
        run_id, project_id, agent_id, at, raw_bytes, delivered_bytes
     ) VALUES (?1, ?2, ?3, ?4, ?5, 0)
     ON CONFLICT(run_id) DO UPDATE SET
        project_id = excluded.project_id,
        agent_id = excluded.agent_id,
        at = excluded.at,
        raw_bytes = excluded.raw_bytes";

const ADD_DELIVERED_SQL: &str = "INSERT INTO command_output_bytes (
        run_id, project_id, agent_id, at, raw_bytes, delivered_bytes
     ) VALUES (?1, ?2, ?3, ?4, 0, ?5)
     ON CONFLICT(run_id) DO UPDATE SET
        delivered_bytes = delivered_bytes + excluded.delivered_bytes";

/// SQLite-backed command-output byte counters.
#[derive(Clone)]
pub struct SqliteOutputBytesRepo {
    db: Db,
}

impl SqliteOutputBytesRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }

    async fn upsert(&self, run: &OutputRunRef, sql: &'static str, value: u64) -> AppResult<()> {
        let run = run.clone();
        let value = bytes_i64(value)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                sql,
                params![
                    run.run.to_string(),
                    run.project.to_string(),
                    run.agent.map(|id| id.to_string()),
                    time_to_nanos(run.at).map_err(AppError::from)?,
                    value,
                ],
            )
        })
        .await
    }
}

fn bytes_i64(value: u64) -> AppResult<i64> {
    i64::try_from(value).map_err(|_| AppError::Storage("output byte count overflow".into()))
}

fn bytes_u64(value: i64) -> AppResult<u64> {
    u64::try_from(value).map_err(|_| AppError::Storage("output byte count out of range".into()))
}

#[async_trait::async_trait]
impl OutputBytesRepo for SqliteOutputBytesRepo {
    async fn set_raw(&self, run: &OutputRunRef, raw_bytes: u64) -> AppResult<()> {
        self.upsert(run, SET_RAW_SQL, raw_bytes).await
    }

    async fn add_delivered(&self, run: &OutputRunRef, bytes: u64) -> AppResult<()> {
        self.upsert(run, ADD_DELIVERED_SQL, bytes).await
    }

    async fn totals(&self, filter: OutputBytesFilter) -> AppResult<OutputBytes> {
        let since = time_to_nanos(filter.since).map_err(AppError::from)?;
        let project = filter.project.map(|id| id.to_string());
        let agent = filter.agent.map(|id| id.to_string());
        blocking(&self.db, move |conn| {
            let (raw, delivered): (i64, i64) = conn
                .query_row(
                    "SELECT COALESCE(SUM(raw_bytes), 0), COALESCE(SUM(delivered_bytes), 0)
                     FROM command_output_bytes
                     WHERE at >= ?1
                       AND (?2 IS NULL OR project_id = ?2)
                       AND (?3 IS NULL OR agent_id = ?3)",
                    params![since, project, agent],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(StoreError::from)?;
            Ok(OutputBytes {
                raw_bytes: bytes_u64(raw)?,
                delivered_bytes: bytes_u64(delivered)?,
            })
        })
        .await
    }
}

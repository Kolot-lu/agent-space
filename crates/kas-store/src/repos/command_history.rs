//! SQLite [`CommandHistoryRepo`](kas_app::CommandHistoryRepo).

use crate::codec::{nanos_to_time, time_to_nanos};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::blocking;
use kas_app::{
    AppError, AppResult, COMMAND_HISTORY_KEEP, COMMAND_HISTORY_MAX_AGE, CommandHistoryRepo,
    RunSample,
};
use kas_domain::ProjectId;
use rusqlite::params;

/// SQLite-backed costs of past command runs.
#[derive(Clone)]
pub struct SqliteCommandHistoryRepo {
    db: Db,
}

impl SqliteCommandHistoryRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl CommandHistoryRepo for SqliteCommandHistoryRepo {
    async fn recent(&self, project: ProjectId, signature: &str) -> AppResult<Vec<RunSample>> {
        let project = project.to_string();
        let signature = signature.to_owned();
        let keep = i64::try_from(COMMAND_HISTORY_KEEP).unwrap_or(i64::MAX);
        let rows = blocking(&self.db, move |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT at, duration_ms, peak_rss_bytes, succeeded FROM command_history
                     WHERE project_id = ?1 AND signature = ?2 ORDER BY id DESC LIMIT ?3",
                )
                .map_err(StoreError::from)?;
            let rows = statement
                .query_map(params![project, signature, keep], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, Option<i64>>(2)?,
                        row.get::<_, bool>(3)?,
                    ))
                })
                .map_err(StoreError::from)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| AppError::from(StoreError::from(err)))
        })
        .await?;
        rows.into_iter()
            .map(|(at, duration_ms, peak, succeeded)| {
                Ok(RunSample {
                    at: nanos_to_time(at).map_err(AppError::from)?,
                    duration: time::Duration::milliseconds(duration_ms),
                    peak_rss_bytes: peak.and_then(|peak| u64::try_from(peak).ok()),
                    succeeded,
                })
            })
            .collect()
    }

    async fn record(
        &self,
        project: ProjectId,
        signature: &str,
        sample: RunSample,
    ) -> AppResult<()> {
        let project = project.to_string();
        let signature = signature.to_owned();
        let at = time_to_nanos(sample.at).map_err(AppError::from)?;
        let oldest = time_to_nanos(sample.at - COMMAND_HISTORY_MAX_AGE).map_err(AppError::from)?;
        let duration = i64::try_from(sample.duration.whole_milliseconds()).unwrap_or(i64::MAX);
        let peak = sample
            .peak_rss_bytes
            .map(|peak| i64::try_from(peak).unwrap_or(i64::MAX));
        let keep = i64::try_from(COMMAND_HISTORY_KEEP).unwrap_or(i64::MAX);
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            tx.execute(
                "INSERT INTO command_history
                     (project_id, signature, at, duration_ms, peak_rss_bytes, succeeded)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![project, signature, at, duration, peak, sample.succeeded],
            )
            .map_err(StoreError::from)?;
            tx.execute(
                "DELETE FROM command_history
                 WHERE project_id = ?1 AND signature = ?2 AND id NOT IN (
                     SELECT id FROM command_history
                     WHERE project_id = ?1 AND signature = ?2 ORDER BY id DESC LIMIT ?3)",
                params![project, signature, keep],
            )
            .map_err(StoreError::from)?;
            tx.execute("DELETE FROM command_history WHERE at < ?1", params![oldest])
                .map_err(StoreError::from)?;
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }
}

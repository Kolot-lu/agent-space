//! Persisted daily backup retention count.

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::AppResult;
use rusqlite::{OptionalExtension, params};

/// Loads the single-row `keep_daily` setting, if any.
pub(super) async fn load(db: &Db) -> AppResult<Option<u32>> {
    blocking(db, move |conn| {
        let row = conn
            .query_row(
                "SELECT keep_daily FROM settings_backup_keep_daily WHERE id = 1",
                [],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(StoreError::from)?;
        let Some(keep) = row else {
            return Ok(None);
        };
        u32::try_from(keep)
            .map(Some)
            .map_err(|_| StoreError::Internal(format!("keep_daily out of range: {keep}")).into())
    })
    .await
}

/// Upserts the single-row `keep_daily` setting.
pub(super) async fn save(db: &Db, keep: u32) -> AppResult<()> {
    let keep_i = i64::from(keep);
    blocking(db, move |conn| {
        execute_unit(
            conn,
            "INSERT INTO settings_backup_keep_daily (id, keep_daily) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET keep_daily = excluded.keep_daily",
            params![keep_i],
        )
    })
    .await
}

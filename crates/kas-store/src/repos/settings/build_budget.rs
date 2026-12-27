//! Persisted budget for build output in agent worktrees.

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::AppResult;
use rusqlite::{OptionalExtension, params};

/// Loads the single-row budget, if the user set one.
pub(super) async fn load(db: &Db) -> AppResult<Option<u64>> {
    blocking(db, move |conn| {
        let row = conn
            .query_row(
                "SELECT bytes FROM settings_build_budget WHERE id = 1",
                [],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(StoreError::from)?;
        row.map(|bytes| {
            u64::try_from(bytes).map_err(|_| {
                StoreError::Internal(format!("build budget out of range: {bytes}")).into()
            })
        })
        .transpose()
    })
    .await
}

/// Upserts the single-row budget, or deletes it to return to the default.
pub(super) async fn save(db: &Db, bytes: Option<u64>) -> AppResult<()> {
    let stored = bytes.map(|bytes| i64::try_from(bytes).unwrap_or(i64::MAX));
    blocking(db, move |conn| match stored {
        Some(bytes) => execute_unit(
            conn,
            "INSERT INTO settings_build_budget (id, bytes) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET bytes = excluded.bytes",
            params![bytes],
        ),
        None => execute_unit(conn, "DELETE FROM settings_build_budget WHERE id = 1", []),
    })
    .await
}

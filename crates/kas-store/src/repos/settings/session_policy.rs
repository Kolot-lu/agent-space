//! Persisted agent session policy (one JSON row).

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::{AppResult, SessionPolicy};
use rusqlite::{OptionalExtension, params};

/// Loads the single-row policy, if any.
pub(super) async fn load(db: &Db) -> AppResult<Option<SessionPolicy>> {
    blocking(db, move |conn| {
        let payload = conn
            .query_row(
                "SELECT payload FROM settings_session_policy WHERE id = 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(StoreError::from)?;
        let Some(payload) = payload else {
            return Ok(None);
        };
        serde_json::from_str(&payload)
            .map(Some)
            .map_err(|err| StoreError::from(err).into())
    })
    .await
}

/// Upserts the single-row policy.
pub(super) async fn save(db: &Db, policy: SessionPolicy) -> AppResult<()> {
    let payload = serde_json::to_string(&policy).map_err(StoreError::from)?;
    blocking(db, move |conn| {
        execute_unit(
            conn,
            "INSERT INTO settings_session_policy (id, payload) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET payload = excluded.payload",
            params![payload],
        )
    })
    .await
}

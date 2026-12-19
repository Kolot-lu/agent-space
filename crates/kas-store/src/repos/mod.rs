//! SQLite implementations of repository ports.

mod account_usage;
mod agent;
mod attachments;
mod identity_undo;
mod limit_timers;
mod message;
mod model_catalog;
mod permission;
mod project;
mod settings;
mod task;

pub use account_usage::SqliteAccountUsageRepo;
pub use agent::SqliteAgentRepo;
pub use attachments::SqliteAttachmentRepo;
pub use identity_undo::SqliteIdentityUndoRepo;
pub use limit_timers::SqliteLimitTimerRepo;
pub use message::SqliteMessageRepo;
pub use model_catalog::SqliteModelCatalogRepo;
pub use permission::SqlitePermissionRepo;
pub use project::SqliteProjectRepo;
pub use settings::SqliteSettingsRepo;
pub use task::SqliteTaskRepo;

use crate::codec::from_json;
use crate::db::Db;
use crate::error::StoreError;
use kas_app::{AppError, AppResult};
use rusqlite::{Connection, OptionalExtension, params};
use serde::de::DeserializeOwned;

/// Runs blocking SQLite work on a worker thread.
pub(crate) async fn blocking<T, F>(db: &Db, work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> AppResult<T> + Send + 'static,
{
    let db = db.clone();
    tokio::task::spawn_blocking(move || {
        let mut conn = db.lock()?;
        work(&mut conn)
    })
    .await
    .map_err(StoreError::from)?
}

/// Loads an optional JSON payload column by string id.
pub(crate) fn get_payload_by_id(
    conn: &Connection,
    table: &str,
    id: &str,
) -> AppResult<Option<String>> {
    let sql = format!("SELECT payload FROM {table} WHERE id = ?1");
    conn.query_row(&sql, params![id], |row| row.get(0))
        .optional()
        .map_err(StoreError::from)
        .map_err(AppError::from)
}

/// Decodes an optional JSON payload into `T`.
pub(crate) fn decode_optional_payload<T: DeserializeOwned>(
    payload: Option<String>,
) -> AppResult<Option<T>> {
    match payload {
        None => Ok(None),
        Some(json) => from_json(&json).map(Some).map_err(AppError::from),
    }
}

/// Maps a sequence of JSON payload rows into decoded entities.
pub(crate) fn map_payload_rows<T, I>(rows: I) -> AppResult<Vec<T>>
where
    T: DeserializeOwned,
    I: IntoIterator<Item = Result<String, rusqlite::Error>>,
{
    let mut items = Vec::new();
    for row in rows {
        let json = row.map_err(StoreError::from)?;
        items.push(from_json(&json)?);
    }
    Ok(items)
}

/// Prepares `sql`, binds `params`, and decodes each payload column.
pub(crate) fn query_payloads<T, P>(conn: &Connection, sql: &str, params: P) -> AppResult<Vec<T>>
where
    T: DeserializeOwned,
    P: rusqlite::Params,
{
    let mut stmt = conn.prepare(sql).map_err(StoreError::from)?;
    let rows = stmt
        .query_map(params, |row| row.get::<_, String>(0))
        .map_err(StoreError::from)?;
    map_payload_rows(rows)
}

/// Collects a `query_map` iterator into `AppResult<Vec<_>>`.
pub(crate) fn collect_rows<T, E>(rows: impl IntoIterator<Item = Result<T, E>>) -> AppResult<Vec<T>>
where
    E: Into<StoreError>,
{
    rows.into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(Into::into)
        .map_err(AppError::from)
}

/// Deletes a row by id, mapping zero changes to [`AppError::NotFound`].
pub(crate) fn delete_by_id(
    conn: &Connection,
    table: &str,
    entity: &'static str,
    id: &str,
) -> AppResult<()> {
    let sql = format!("DELETE FROM {table} WHERE id = ?1");
    let changed = conn.execute(&sql, params![id]).map_err(StoreError::from)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity,
            id: id.to_owned(),
        });
    }
    Ok(())
}

/// Runs `Connection::execute` and maps the row count away, converting sqlite errors.
pub(crate) fn execute_unit(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> AppResult<()> {
    conn.execute(sql, params)
        .map(|_| ())
        .map_err(StoreError::from)
        .map_err(AppError::from)
}

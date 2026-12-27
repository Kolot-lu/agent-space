//! SQLite implementations of repository ports.

mod account_usage;
mod agent;
mod attachments;
mod autonomy;
mod changesets;
mod command_history;
mod command_journal;
mod context_snapshots;
mod forge;
mod identity_undo;
mod limit_timers;
mod memory;
mod merge_queue;
mod message;
mod model_catalog;
mod onboarding;
mod output_bytes;
mod permission;
mod plan;
mod preview;
mod project;
mod project_map;
mod prompt_queue;
mod questions;
mod remote;
mod reports;
mod reviews;
mod rules;
mod secrets;
mod settings;
mod storage_marks;
mod task;
mod templates;
mod tooling;
mod update_settings;
mod uploads;
mod usage;

pub use account_usage::SqliteAccountUsageRepo;
pub use agent::SqliteAgentRepo;
pub use attachments::SqliteAttachmentRepo;
pub use autonomy::SqliteAutonomyRepo;
pub use changesets::SqliteChangesetRepo;
pub use command_history::SqliteCommandHistoryRepo;
pub use command_journal::SqliteCommandJournalRepo;
pub use context_snapshots::SqliteContextSnapshotRepo;
pub use forge::SqliteForgeLinkRepo;
pub use identity_undo::SqliteIdentityUndoRepo;
pub use limit_timers::SqliteLimitTimerRepo;
pub use memory::{SqliteCodeMapRepo, SqliteMemoryRepo, SqliteSearchIndex, SqliteSummaryRepo};
pub(crate) use memory::{existing_table as existing_vector_table, store_one as store_vector};
pub use merge_queue::SqliteMergeQueueRepo;
pub use message::SqliteMessageRepo;
pub use model_catalog::SqliteModelCatalogRepo;
pub use onboarding::SqliteOnboardingRepo;
pub use output_bytes::SqliteOutputBytesRepo;
pub use permission::SqlitePermissionRepo;
pub use plan::SqlitePlanRepo;
pub use preview::SqlitePreviewRepo;
pub use project::SqliteProjectRepo;
pub(crate) use project::{ProjectDelete, delete_project_data};
pub use prompt_queue::SqlitePromptQueueRepo;
pub use questions::SqliteQuestionRepo;
pub(crate) use questions::{INSERT_ASKS, asks_json};
pub use remote::{SqlitePairedClientRepo, SqliteRemoteAuditRepo};
pub use reports::{SqliteFeedRepo, SqliteReportRepo};
pub use reviews::SqliteReviewRepo;
pub use rules::SqliteRuleRepo;
pub use secrets::SqliteSecretRepo;
pub use settings::SqliteSettingsRepo;
pub use storage_marks::SqliteStorageMarks;
pub use task::SqliteTaskRepo;
pub use templates::SqliteTemplateRepo;
pub use tooling::SqliteToolingRepo;
pub use update_settings::SqliteUpdateSettings;
pub use uploads::SqliteUploadRepo;
pub use usage::SqliteUsageRepo;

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

/// Converts a `usize` limit into a SQLite integer, saturating at [`i64::MAX`].
pub(crate) fn sql_limit(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}

/// Prepares `sql` and maps every result row into `T`.
pub(crate) fn query_mapped<T, P, F>(
    conn: &Connection,
    sql: &str,
    params: P,
    mapper: F,
) -> AppResult<Vec<T>>
where
    P: rusqlite::Params,
    F: FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
{
    let mut stmt = conn.prepare(sql).map_err(StoreError::from)?;
    let rows = stmt.query_map(params, mapper).map_err(StoreError::from)?;
    collect_rows(rows)
}

/// Reads column `idx` from `row`.
pub(crate) fn column<T>(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<T>
where
    T: rusqlite::types::FromSql,
{
    row.get(idx)
}

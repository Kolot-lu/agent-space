//! SQLite [`UploadRepo`](kas_app::UploadRepo).

use crate::codec::{nanos_to_time, time_to_nanos};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{AppError, AppResult, UploadRecord, UploadRepo};
use kas_domain::{ProjectId, UploadId};
use rusqlite::{OptionalExtension, params};
use time::OffsetDateTime;

const SELECT_ROW: &str =
    "SELECT id, project_id, name, mime, size, sha256, received, updated_at FROM uploads";

/// SQLite-backed unfinished-upload store.
#[derive(Clone)]
pub struct SqliteUploadRepo {
    db: Db,
}

impl SqliteUploadRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl UploadRepo for SqliteUploadRepo {
    async fn save(&self, upload: &UploadRecord) -> AppResult<()> {
        let id = upload.id.to_string();
        let project = upload.project.to_string();
        let name = upload.name.clone();
        let mime = upload.mime.clone();
        let size = to_i64(upload.size)?;
        let sha256 = upload.sha256.clone();
        let received = to_i64(upload.received)?;
        let updated_at = time_to_nanos(upload.updated_at).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO uploads
                    (id, project_id, name, mime, size, sha256, received, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    name = excluded.name,
                    mime = excluded.mime,
                    size = excluded.size,
                    sha256 = excluded.sha256,
                    received = excluded.received,
                    updated_at = excluded.updated_at",
                params![id, project, name, mime, size, sha256, received, updated_at],
            )
        })
        .await
    }

    async fn get(&self, id: UploadId) -> AppResult<Option<UploadRecord>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            query_optional(conn, &format!("{SELECT_ROW} WHERE id = ?1"), params![key])
        })
        .await
    }

    async fn find_open(
        &self,
        project: ProjectId,
        sha256: &str,
        size: u64,
    ) -> AppResult<Option<UploadRecord>> {
        let project = project.to_string();
        let sha256 = sha256.to_owned();
        let size = to_i64(size)?;
        blocking(&self.db, move |conn| {
            query_optional(
                conn,
                &format!(
                    "{SELECT_ROW}
                     WHERE project_id = ?1 AND sha256 = ?2 AND size = ?3
                     ORDER BY updated_at ASC, id ASC
                     LIMIT 1"
                ),
                params![project, sha256, size],
            )
        })
        .await
    }

    async fn set_received(
        &self,
        id: UploadId,
        received: u64,
        updated_at: OffsetDateTime,
    ) -> AppResult<()> {
        let key = id.to_string();
        let received = to_i64(received)?;
        let updated_at = time_to_nanos(updated_at).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "UPDATE uploads SET received = ?2, updated_at = ?3 WHERE id = ?1",
                params![key, received, updated_at],
            )
        })
        .await
    }

    async fn delete(&self, id: UploadId) -> AppResult<()> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            execute_unit(conn, "DELETE FROM uploads WHERE id = ?1", params![key])
        })
        .await
    }

    async fn stale(&self, older_than: OffsetDateTime) -> AppResult<Vec<UploadRecord>> {
        let cutoff = time_to_nanos(older_than).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "{SELECT_ROW} WHERE updated_at < ?1 ORDER BY updated_at ASC, id ASC"
                ))
                .map_err(StoreError::from)?;
            let rows = stmt
                .query_map(params![cutoff], read_raw_row)
                .map_err(StoreError::from)?;
            collect_rows(rows)?.into_iter().map(decode_row).collect()
        })
        .await
    }
}

type RawRow = (String, String, String, String, i64, String, i64, i64);

fn query_optional(
    conn: &rusqlite::Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> AppResult<Option<UploadRecord>> {
    let row = conn
        .query_row(sql, params, read_raw_row)
        .optional()
        .map_err(StoreError::from)?;
    row.map(decode_row).transpose()
}

fn read_raw_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
    ))
}

fn decode_row(
    (id, project, name, mime, size, sha256, received, updated_at): RawRow,
) -> AppResult<UploadRecord> {
    Ok(UploadRecord {
        id: id.parse::<UploadId>().map_err(AppError::from)?,
        project: project.parse::<ProjectId>().map_err(AppError::from)?,
        name,
        mime,
        size: to_u64(size)?,
        sha256,
        received: to_u64(received)?,
        updated_at: nanos_to_time(updated_at).map_err(AppError::from)?,
    })
}

fn to_i64(value: u64) -> AppResult<i64> {
    i64::try_from(value).map_err(|_| AppError::Storage("upload size exceeds i64".into()))
}

fn to_u64(value: i64) -> AppResult<u64> {
    u64::try_from(value).map_err(|_| AppError::Storage(format!("invalid upload size {value}")))
}

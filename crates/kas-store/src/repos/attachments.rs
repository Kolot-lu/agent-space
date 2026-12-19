//! SQLite [`AttachmentRepo`](kas_app::AttachmentRepo).

use crate::codec::{nanos_to_time, time_to_nanos};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows, execute_unit};
use kas_app::{AppError, AppResult, AttachmentRepo};
use kas_domain::{Attachment, AttachmentId, ProjectId};
use rusqlite::{OptionalExtension, params};

const SELECT_ROW: &str =
    "SELECT id, project_id, name, mime, size, sha256, created_at FROM attachments";

/// SQLite-backed chat attachment store.
#[derive(Clone)]
pub struct SqliteAttachmentRepo {
    db: Db,
}

impl SqliteAttachmentRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl AttachmentRepo for SqliteAttachmentRepo {
    async fn save(&self, attachment: &Attachment) -> AppResult<()> {
        let id = attachment.id().to_string();
        let project = attachment.project().to_string();
        let name = attachment.name().to_owned();
        let mime = attachment.mime().to_owned();
        let size = i64::try_from(attachment.size())
            .map_err(|_| AppError::Storage("attachment size exceeds i64".into()))?;
        let sha256 = attachment.sha256().to_owned();
        let created_at = encode_created_at(attachment.created_at())?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO attachments
                    (id, project_id, name, mime, size, sha256, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    name = excluded.name,
                    mime = excluded.mime,
                    size = excluded.size,
                    sha256 = excluded.sha256,
                    created_at = excluded.created_at",
                params![id, project, name, mime, size, sha256, created_at],
            )
        })
        .await
    }

    async fn get(&self, id: AttachmentId) -> AppResult<Option<Attachment>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            query_optional(conn, &format!("{SELECT_ROW} WHERE id = ?1"), params![key])
        })
        .await
    }

    async fn list_by_project(
        &self,
        project: ProjectId,
        limit: usize,
    ) -> AppResult<Vec<Attachment>> {
        let project = project.to_string();
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        blocking(&self.db, move |conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "{SELECT_ROW}
                     WHERE project_id = ?1
                     ORDER BY CAST(created_at AS INTEGER) DESC, id DESC
                     LIMIT ?2"
                ))
                .map_err(StoreError::from)?;
            let rows = stmt
                .query_map(params![project, limit], read_raw_row)
                .map_err(StoreError::from)?;
            collect_rows(rows)?.into_iter().map(decode_row).collect()
        })
        .await
    }

    async fn find_by_hash(
        &self,
        project: ProjectId,
        sha256: &str,
    ) -> AppResult<Option<Attachment>> {
        let project = project.to_string();
        let sha256 = sha256.to_owned();
        blocking(&self.db, move |conn| {
            query_optional(
                conn,
                &format!(
                    "{SELECT_ROW}
                     WHERE project_id = ?1 AND sha256 = ?2
                     ORDER BY CAST(created_at AS INTEGER) ASC, id ASC
                     LIMIT 1"
                ),
                params![project, sha256],
            )
        })
        .await
    }
}

type RawRow = (String, String, String, String, i64, String, String);

fn query_optional(
    conn: &rusqlite::Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> AppResult<Option<Attachment>> {
    let row = conn
        .query_row(sql, params, read_raw_row)
        .optional()
        .map_err(StoreError::from)?;
    row.map(decode_row).transpose()
}

fn read_raw_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawRow> {
    let id = row.get(0)?;
    let project = row.get(1)?;
    let name = row.get(2)?;
    let mime = row.get(3)?;
    let size = row.get(4)?;
    let sha256 = row.get(5)?;
    let created_at = row.get(6)?;
    Ok((id, project, name, mime, size, sha256, created_at))
}

fn decode_row(
    (id, project, name, mime, size, sha256, created_at): RawRow,
) -> AppResult<Attachment> {
    let id = id.parse::<AttachmentId>().map_err(AppError::from)?;
    let project = project.parse::<ProjectId>().map_err(AppError::from)?;
    let size = u64::try_from(size)
        .map_err(|_| AppError::Storage(format!("invalid attachment size {size}")))?;
    Attachment::new(
        id,
        project,
        name,
        mime,
        size,
        sha256,
        decode_created_at(&created_at)?,
    )
    .map_err(AppError::from)
}

fn encode_created_at(at: time::OffsetDateTime) -> AppResult<String> {
    time_to_nanos(at)
        .map(|nanos| nanos.to_string())
        .map_err(AppError::from)
}

fn decode_created_at(raw: &str) -> AppResult<time::OffsetDateTime> {
    let nanos = raw
        .parse::<i64>()
        .map_err(|err| AppError::Storage(format!("invalid attachment timestamp `{raw}`: {err}")))?;
    nanos_to_time(nanos).map_err(AppError::from)
}

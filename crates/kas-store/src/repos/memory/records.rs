//! SQLite [`MemoryRepo`](kas_app::MemoryRepo).

use super::names::{
    decode_links, encode_links, enum_text, json_text, parse_enum, parse_json, placeholders,
};
use crate::codec::{nanos_to_time, time_to_nanos};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, column, execute_unit, query_mapped, sql_limit};
use kas_app::ports::{MemoryRepo, RecordFilter};
use kas_app::{AppError, AppResult};
use kas_domain::{
    MemoryKind, MemoryRecord, MemoryRecordId, ProjectId, RecordLink, RecordStatus, Sender,
};
use rusqlite::{OptionalExtension, params, params_from_iter, types::Value};
use std::fmt::Write;

const SELECT_ROW: &str = "SELECT id, project_id, kind, status, title, body, tags, links, author,
            created_at, supersedes, superseded_by FROM memory_records";

/// SQLite-backed memory-record store.
#[derive(Clone)]
pub struct SqliteMemoryRepo {
    db: Db,
}

impl SqliteMemoryRepo {
    /// Wraps the shared store connection.
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl MemoryRepo for SqliteMemoryRepo {
    async fn save(&self, record: &MemoryRecord) -> AppResult<()> {
        let row = encode_record(record)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO memory_records
                    (id, project_id, kind, status, title, body, tags, links, author,
                     created_at, supersedes, superseded_by)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET
                    project_id = excluded.project_id,
                    kind = excluded.kind,
                    status = excluded.status,
                    title = excluded.title,
                    body = excluded.body,
                    tags = excluded.tags,
                    links = excluded.links,
                    author = excluded.author,
                    created_at = excluded.created_at,
                    supersedes = excluded.supersedes,
                    superseded_by = excluded.superseded_by",
                params![
                    row.id,
                    row.project_id,
                    row.kind,
                    row.status,
                    row.title,
                    row.body,
                    row.tags,
                    row.links,
                    row.author,
                    row.created_at,
                    row.supersedes,
                    row.superseded_by
                ],
            )
        })
        .await
    }

    async fn get(&self, id: MemoryRecordId) -> AppResult<Option<MemoryRecord>> {
        let key = id.to_string();
        blocking(&self.db, move |conn| {
            let row = conn
                .query_row(
                    &format!("{SELECT_ROW} WHERE id = ?1"),
                    params![key],
                    read_raw_row,
                )
                .optional()
                .map_err(StoreError::from)?;
            row.map(decode_record).transpose()
        })
        .await
    }

    async fn list(
        &self,
        project: ProjectId,
        filter: &RecordFilter,
    ) -> AppResult<Vec<MemoryRecord>> {
        let project = project.to_string();
        let kinds = enum_list(&filter.kinds)?;
        let statuses = enum_list(&filter.statuses)?;
        let tag = filter.tag.as_ref().map(|tag| tag.to_ascii_lowercase());
        let path_prefix = filter.path_prefix.clone();
        let limit = sql_limit(filter.limit);
        blocking(&self.db, move |conn| {
            list_records(conn, &project, &kinds, &statuses, tag, path_prefix, limit)
        })
        .await
    }
}

struct EncodedRecord {
    id: String,
    project_id: String,
    kind: String,
    status: String,
    title: String,
    body: String,
    tags: String,
    links: String,
    author: String,
    created_at: i64,
    supersedes: Option<String>,
    superseded_by: Option<String>,
}

fn encode_record(record: &MemoryRecord) -> AppResult<EncodedRecord> {
    Ok(EncodedRecord {
        id: record.id().to_string(),
        project_id: record.project().to_string(),
        kind: enum_text(record.kind())?,
        status: enum_text(record.status())?,
        title: record.title().to_owned(),
        body: record.body().to_owned(),
        tags: json_text(&record.tags())?,
        links: encode_links(record.links())?,
        author: json_text(&record.author())?,
        created_at: time_to_nanos(record.created_at()).map_err(AppError::from)?,
        supersedes: record.supersedes().map(|id| id.to_string()),
        superseded_by: record.superseded_by().map(|id| id.to_string()),
    })
}

type RawRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    i64,
    Option<String>,
    Option<String>,
);

fn read_raw_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawRow> {
    Ok((
        column(row, 0)?,
        column(row, 1)?,
        column(row, 2)?,
        column(row, 3)?,
        column(row, 4)?,
        column(row, 5)?,
        column(row, 6)?,
        column(row, 7)?,
        column(row, 8)?,
        column(row, 9)?,
        column(row, 10)?,
        column(row, 11)?,
    ))
}

fn decode_record(raw: RawRow) -> AppResult<MemoryRecord> {
    let (
        id,
        project,
        kind,
        status,
        title,
        body,
        tags,
        links,
        author,
        created_at,
        supersedes,
        superseded_by,
    ) = raw;
    let parsed_id = id
        .parse::<MemoryRecordId>()
        .map_err(|err| AppError::Storage(format!("memory record `{id}`: {err}")))?;
    let project = project
        .parse::<ProjectId>()
        .map_err(|err| AppError::Storage(format!("memory record `{id}` project: {err}")))?;
    MemoryRecord::restore(
        parsed_id,
        project,
        parse_enum::<MemoryKind>(&kind, "kind")?,
        title,
        body,
        parse_json(&tags, "tags")?,
        decode_links(&links)?,
        parse_enum::<RecordStatus>(&status, "status")?,
        parse_json::<Sender>(&author, "author")?,
        nanos_to_time(created_at).map_err(AppError::from)?,
        parse_optional_id(supersedes.as_deref())?,
        parse_optional_id(superseded_by.as_deref())?,
    )
    .map_err(|err| AppError::Storage(format!("memory record `{id}`: {err}")))
}

fn parse_optional_id(raw: Option<&str>) -> AppResult<Option<MemoryRecordId>> {
    raw.map(|id| {
        id.parse::<MemoryRecordId>()
            .map_err(|err| AppError::Storage(format!("memory record id `{id}`: {err}")))
    })
    .transpose()
}

fn enum_list<T: Copy + SerializeKind>(values: &[T]) -> AppResult<Vec<String>> {
    values.iter().copied().map(SerializeKind::as_sql).collect()
}

trait SerializeKind: Copy {
    fn as_sql(self) -> AppResult<String>;
}

impl SerializeKind for MemoryKind {
    fn as_sql(self) -> AppResult<String> {
        enum_text(self)
    }
}

impl SerializeKind for RecordStatus {
    fn as_sql(self) -> AppResult<String> {
        enum_text(self)
    }
}

fn list_records(
    conn: &rusqlite::Connection,
    project: &str,
    kinds: &[String],
    statuses: &[String],
    tag: Option<String>,
    path_prefix: Option<String>,
    limit: i64,
) -> AppResult<Vec<MemoryRecord>> {
    let mut sql = format!("{SELECT_ROW} WHERE project_id = ?");
    let mut values: Vec<Value> = vec![Value::Text(project.to_owned())];
    push_in_filter(&mut sql, &mut values, "kind", kinds);
    push_in_filter(&mut sql, &mut values, "status", statuses);
    if let Some(tag) = tag {
        sql.push_str(
            " AND EXISTS (SELECT 1 FROM json_each(memory_records.tags) WHERE json_each.value = ?)",
        );
        values.push(Value::Text(tag));
    }
    sql.push_str(" ORDER BY created_at DESC, id DESC");
    if path_prefix.is_none() {
        sql.push_str(" LIMIT ?");
        values.push(Value::Integer(limit));
    }
    let mut records: Vec<MemoryRecord> =
        query_mapped(conn, &sql, params_from_iter(values), read_raw_row)?
            .into_iter()
            .map(decode_record)
            .collect::<AppResult<_>>()?;
    if let Some(prefix) = path_prefix {
        records.retain(|record| {
            record.links().iter().any(|link| match link {
                RecordLink::Path(path) => path.starts_with(&prefix),
                RecordLink::Task(_) | RecordLink::Record(_) => false,
            })
        });
        let keep = usize::try_from(limit).unwrap_or(usize::MAX);
        records.truncate(keep);
    }
    Ok(records)
}

fn push_in_filter(sql: &mut String, values: &mut Vec<Value>, column: &str, items: &[String]) {
    if items.is_empty() {
        return;
    }
    let _ = write!(sql, " AND {column} IN ({})", placeholders(items.len()));
    values.extend(items.iter().cloned().map(Value::Text));
}

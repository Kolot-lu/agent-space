//! SQLite [`ContextSnapshotRepo`](kas_app::ports::ContextSnapshotRepo).

use crate::codec::{from_json, nanos_to_time, parse_id, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, column, execute_unit};
use kas_app::ports::{ContextSnapshot, ContextSnapshotRepo};
use kas_app::{AppError, AppResult};
use kas_domain::{
    AgentId, ContextPack, MemoryRecordId, MessageId, PackItem, PackSection, PackSectionKind,
    PackSource, TaskId,
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// SQLite-backed append-only context snapshot store.
#[derive(Clone)]
pub struct SqliteContextSnapshotRepo {
    db: Db,
}

impl SqliteContextSnapshotRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

struct StoredSnapshot {
    task_id: String,
    agent_id: String,
    pack: String,
    delivered_at: i64,
}

#[async_trait::async_trait]
impl ContextSnapshotRepo for SqliteContextSnapshotRepo {
    async fn save(&self, snapshot: &ContextSnapshot) -> AppResult<()> {
        let task_id = snapshot.task.to_string();
        let agent_id = snapshot.agent.to_string();
        let pack = encode_pack(&snapshot.pack)?;
        let delivered_at = time_to_nanos(snapshot.delivered_at).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO context_snapshots (task_id, agent_id, pack, delivered_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![task_id, agent_id, pack, delivered_at],
            )
        })
        .await
    }

    async fn latest(&self, task: TaskId) -> AppResult<Option<ContextSnapshot>> {
        let key = task.to_string();
        blocking(&self.db, move |conn| {
            let row = conn
                .query_row(
                    "SELECT task_id, agent_id, pack, delivered_at
                     FROM context_snapshots
                     WHERE task_id = ?1
                     ORDER BY delivered_at DESC, id DESC
                     LIMIT 1",
                    params![key],
                    map_row,
                )
                .optional()
                .map_err(StoreError::from)?;
            row.as_ref().map(decode_snapshot).transpose()
        })
        .await
    }
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredSnapshot> {
    Ok(StoredSnapshot {
        task_id: column(row, 0)?,
        agent_id: column(row, 1)?,
        pack: column(row, 2)?,
        delivered_at: column(row, 3)?,
    })
}

fn decode_snapshot(row: &StoredSnapshot) -> AppResult<ContextSnapshot> {
    Ok(ContextSnapshot {
        task: parse_id::<TaskId>(&row.task_id, "task")?,
        agent: parse_id::<AgentId>(&row.agent_id, "agent")?,
        pack: decode_pack(&row.pack)?,
        delivered_at: nanos_to_time(row.delivered_at).map_err(AppError::from)?,
    })
}

/// Domain serde cannot emit internally tagged [`PackSource`] newtype variants.
fn encode_pack(pack: &ContextPack) -> AppResult<String> {
    to_json(&StoredPack::from_pack(pack)).map_err(AppError::from)
}

fn decode_pack(raw: &str) -> AppResult<ContextPack> {
    from_json::<StoredPack>(raw)
        .map_err(AppError::from)
        .map(StoredPack::into_pack)
}

#[derive(Serialize, Deserialize)]
struct StoredPack {
    task: TaskId,
    budget: u32,
    tokens: u32,
    sections: Vec<StoredSection>,
    notes: Vec<String>,
    built_at: OffsetDateTime,
}

#[derive(Serialize, Deserialize)]
struct StoredSection {
    kind: PackSectionKind,
    items: Vec<StoredItem>,
    tokens: u32,
    dropped: u32,
}

#[derive(Serialize, Deserialize)]
struct StoredItem {
    text: String,
    tokens: u32,
    source: StoredSource,
}

/// Struct-shaped sources so internally tagged JSON can round-trip every variant.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum StoredSource {
    Task { id: TaskId },
    Record { id: MemoryRecordId },
    Summary { path: String },
    Symbol { path: String, qualified: String },
    Message { id: MessageId },
}

impl StoredPack {
    fn from_pack(pack: &ContextPack) -> Self {
        Self {
            task: pack.task,
            budget: pack.budget,
            tokens: pack.tokens,
            sections: pack
                .sections
                .iter()
                .map(StoredSection::from_section)
                .collect(),
            notes: pack.notes.clone(),
            built_at: pack.built_at,
        }
    }

    fn into_pack(self) -> ContextPack {
        ContextPack {
            task: self.task,
            budget: self.budget,
            tokens: self.tokens,
            sections: self
                .sections
                .into_iter()
                .map(StoredSection::into_section)
                .collect(),
            notes: self.notes,
            built_at: self.built_at,
        }
    }
}

impl StoredSection {
    fn from_section(section: &PackSection) -> Self {
        Self {
            kind: section.kind,
            items: section.items.iter().map(StoredItem::from_item).collect(),
            tokens: section.tokens,
            dropped: section.dropped,
        }
    }

    fn into_section(self) -> PackSection {
        PackSection {
            kind: self.kind,
            items: self.items.into_iter().map(StoredItem::into_item).collect(),
            tokens: self.tokens,
            dropped: self.dropped,
        }
    }
}

impl StoredItem {
    fn from_item(item: &PackItem) -> Self {
        Self {
            text: item.text.clone(),
            tokens: item.tokens,
            source: StoredSource::from_source(&item.source),
        }
    }

    fn into_item(self) -> PackItem {
        PackItem {
            text: self.text,
            tokens: self.tokens,
            source: self.source.into_source(),
        }
    }
}

impl StoredSource {
    fn from_source(source: &PackSource) -> Self {
        match source {
            PackSource::Task(id) => Self::Task { id: *id },
            PackSource::Record(id) => Self::Record { id: *id },
            PackSource::Summary { path } => Self::Summary { path: path.clone() },
            PackSource::Symbol { path, qualified } => Self::Symbol {
                path: path.clone(),
                qualified: qualified.clone(),
            },
            PackSource::Message(id) => Self::Message { id: *id },
        }
    }

    fn into_source(self) -> PackSource {
        match self {
            Self::Task { id } => PackSource::Task(id),
            Self::Record { id } => PackSource::Record(id),
            Self::Summary { path } => PackSource::Summary { path },
            Self::Symbol { path, qualified } => PackSource::Symbol { path, qualified },
            Self::Message { id } => PackSource::Message(id),
        }
    }
}

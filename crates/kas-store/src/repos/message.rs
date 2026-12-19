//! SQLite [`MessageRepo`](kas_app::MessageRepo).

use crate::codec::{from_json, time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows};
use kas_app::{AppError, AppResult, MessageRepo};
use kas_domain::{AgentId, AttachmentId, Message, MessageId, ProjectId, Recipient};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed message repository.
#[derive(Clone)]
pub struct SqliteMessageRepo {
    db: Db,
}

impl SqliteMessageRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl MessageRepo for SqliteMessageRepo {
    async fn get(&self, id: MessageId) -> AppResult<Option<Message>> {
        blocking(&self.db, move |conn| {
            let row = conn
                .query_row(
                    "SELECT payload, attachments FROM messages WHERE id = ?1",
                    params![id.to_string()],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()
                .map_err(StoreError::from)?;
            match row {
                None => Ok(None),
                Some((payload, attachments)) => decode_message(&payload, &attachments).map(Some),
            }
        })
        .await
    }

    async fn save(&self, message: &Message) -> AppResult<()> {
        let message = message.clone();
        blocking(&self.db, move |conn| {
            let recipient_agent_id = match message.to() {
                Recipient::Agent { id } => Some(id.to_string()),
                Recipient::Role { .. } | Recipient::Broadcast => None,
            };
            let created = time_to_nanos(message.created_at())?;
            let read_at = message.read_at().map(time_to_nanos).transpose()?;
            let payload = to_json(&message)?;
            let attachments = encode_attachment_ids(message.attachments())?;
            conn.execute(
                "INSERT INTO messages (
                    id, project_id, recipient_agent_id, created_at_nanos, read_at_nanos, payload,
                    attachments
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                   project_id = excluded.project_id,
                   recipient_agent_id = excluded.recipient_agent_id,
                   created_at_nanos = excluded.created_at_nanos,
                   read_at_nanos = excluded.read_at_nanos,
                   payload = excluded.payload,
                   attachments = excluded.attachments",
                params![
                    message.id().to_string(),
                    message.project_id().to_string(),
                    recipient_agent_id,
                    created,
                    read_at,
                    payload,
                    attachments
                ],
            )
            .map(|_| ())
            .map_err(StoreError::from)
            .map_err(AppError::from)
        })
        .await
    }

    async fn inbox(&self, agent: AgentId, unread_only: bool) -> AppResult<Vec<Message>> {
        blocking(&self.db, move |conn| {
            let sql = if unread_only {
                "SELECT payload, attachments FROM messages
                 WHERE recipient_agent_id = ?1 AND read_at_nanos IS NULL
                 ORDER BY created_at_nanos ASC, id ASC"
            } else {
                "SELECT payload, attachments FROM messages
                 WHERE recipient_agent_id = ?1
                 ORDER BY created_at_nanos ASC, id ASC"
            };
            query_messages(conn, sql, params![agent.to_string()])
        })
        .await
    }

    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Message>> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        blocking(&self.db, move |conn| {
            let mut messages = query_messages(
                conn,
                "SELECT payload, attachments FROM messages
                 WHERE project_id = ?1
                 ORDER BY created_at_nanos DESC, id DESC
                 LIMIT ?2",
                params![project.to_string(), limit],
            )?;
            messages.reverse();
            Ok(messages)
        })
        .await
    }
}

fn query_messages(
    conn: &rusqlite::Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> AppResult<Vec<Message>> {
    let mut stmt = conn.prepare(sql).map_err(StoreError::from)?;
    let rows = stmt
        .query_map(params, |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(StoreError::from)?;
    let raw = collect_rows(rows)?;
    raw.into_iter()
        .map(|(payload, attachments)| decode_message(&payload, &attachments))
        .collect()
}

fn decode_message(payload: &str, attachments: &str) -> AppResult<Message> {
    let message: Message = from_json(payload).map_err(AppError::from)?;
    let ids = decode_attachment_ids(attachments)?;
    Ok(message.with_attachments(ids))
}

fn encode_attachment_ids(ids: &[AttachmentId]) -> AppResult<String> {
    let text: Vec<String> = ids.iter().map(ToString::to_string).collect();
    serde_json::to_string(&text).map_err(|err| AppError::Storage(err.to_string()))
}

fn decode_attachment_ids(raw: &str) -> AppResult<Vec<AttachmentId>> {
    let ids: Vec<String> =
        serde_json::from_str(raw).map_err(|err| AppError::Storage(err.to_string()))?;
    ids.into_iter()
        .map(|id| id.parse::<AttachmentId>().map_err(AppError::from))
        .collect()
}

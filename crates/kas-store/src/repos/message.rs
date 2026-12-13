//! SQLite [`MessageRepo`](kas_app::MessageRepo).

use crate::codec::{time_to_nanos, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, decode_optional_payload, get_payload_by_id, query_payloads};
use kas_app::{AppError, AppResult, MessageRepo};
use kas_domain::{AgentId, Message, MessageId, ProjectId, Recipient};
use rusqlite::params;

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
            let payload = get_payload_by_id(conn, "messages", &id.to_string())?;
            decode_optional_payload(payload)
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
            conn.execute(
                "INSERT INTO messages (
                    id, project_id, recipient_agent_id, created_at_nanos, read_at_nanos, payload
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                   project_id = excluded.project_id,
                   recipient_agent_id = excluded.recipient_agent_id,
                   created_at_nanos = excluded.created_at_nanos,
                   read_at_nanos = excluded.read_at_nanos,
                   payload = excluded.payload",
                params![
                    message.id().to_string(),
                    message.project_id().to_string(),
                    recipient_agent_id,
                    created,
                    read_at,
                    payload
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
                "SELECT payload FROM messages
                 WHERE recipient_agent_id = ?1 AND read_at_nanos IS NULL
                 ORDER BY created_at_nanos ASC, id ASC"
            } else {
                "SELECT payload FROM messages
                 WHERE recipient_agent_id = ?1
                 ORDER BY created_at_nanos ASC, id ASC"
            };
            query_payloads(conn, sql, params![agent.to_string()])
        })
        .await
    }

    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Message>> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        blocking(&self.db, move |conn| {
            let mut messages = query_payloads(
                conn,
                "SELECT payload FROM messages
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

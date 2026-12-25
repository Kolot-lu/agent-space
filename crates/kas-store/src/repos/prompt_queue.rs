//! SQLite [`PromptQueueRepo`](kas_app::PromptQueueRepo).

use crate::codec::{time_to_nanos, to_json};
use crate::db::Db;
use crate::repos::{
    blocking, decode_optional_payload, execute_unit, get_payload_by_id, query_payloads,
};
use kas_app::{AppResult, PromptQueueRepo};
use kas_domain::{AgentId, QueuedPrompt, QueuedPromptId};
use rusqlite::params;

/// SQLite-backed queue of prompts waiting for a running turn to end.
#[derive(Clone)]
pub struct SqlitePromptQueueRepo {
    db: Db,
}

impl SqlitePromptQueueRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl PromptQueueRepo for SqlitePromptQueueRepo {
    async fn list(&self, agent: AgentId) -> AppResult<Vec<QueuedPrompt>> {
        blocking(&self.db, move |conn| {
            query_payloads(
                conn,
                "SELECT payload FROM queued_prompts WHERE agent_id = ?1
                 ORDER BY created_at_nanos ASC, id ASC",
                params![agent.to_string()],
            )
        })
        .await
    }

    async fn get(&self, id: QueuedPromptId) -> AppResult<Option<QueuedPrompt>> {
        blocking(&self.db, move |conn| {
            decode_optional_payload(get_payload_by_id(conn, "queued_prompts", &id.to_string())?)
        })
        .await
    }

    async fn save(&self, prompt: &QueuedPrompt) -> AppResult<()> {
        let prompt = prompt.clone();
        blocking(&self.db, move |conn| {
            let created = time_to_nanos(prompt.created_at())?;
            let payload = to_json(&prompt)?;
            execute_unit(
                conn,
                "INSERT INTO queued_prompts (id, agent_id, created_at_nanos, payload)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET payload = excluded.payload",
                params![
                    prompt.id().to_string(),
                    prompt.agent().to_string(),
                    created,
                    payload
                ],
            )
        })
        .await
    }

    async fn remove(&self, ids: &[QueuedPromptId]) -> AppResult<()> {
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        blocking(&self.db, move |conn| {
            for id in &ids {
                execute_unit(
                    conn,
                    "DELETE FROM queued_prompts WHERE id = ?1",
                    params![id],
                )?;
            }
            Ok(())
        })
        .await
    }
}

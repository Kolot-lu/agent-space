//! In-memory [`MessageRepo`].

use super::table::Table;
use crate::AppResult;
use crate::ports::MessageRepo;
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{AgentId, Message, MessageId, ProjectId, Recipient};
use std::sync::Mutex;

/// In-memory [`MessageRepo`].
#[derive(Default)]
pub struct InMemoryMessageRepo {
    table: Mutex<Table<MessageId, Message>>,
}

impl InMemoryMessageRepo {
    /// Empty message store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes every message for `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        let mut table = lock(&self.table);
        let ids: Vec<MessageId> = table
            .values()
            .filter(|message| message.project_id() == project)
            .map(Message::id)
            .collect();
        for id in ids {
            table.remove(&id);
        }
    }
}

#[async_trait::async_trait]
impl MessageRepo for InMemoryMessageRepo {
    async fn get(&self, id: MessageId) -> AppResult<Option<Message>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn save(&self, message: &Message) -> AppResult<()> {
        lock(&self.table).upsert(message.id(), message.clone());
        Ok(())
    }

    async fn inbox(&self, agent: AgentId, unread_only: bool) -> AppResult<Vec<Message>> {
        let table = lock(&self.table);
        let mut messages: Vec<Message> = table
            .values()
            .filter(|message| {
                matches!(message.to(), Recipient::Agent { id } if *id == agent)
                    && (!unread_only || message.read_at().is_none())
            })
            .cloned()
            .collect();
        sort_by_created_then_id(&mut messages, Message::created_at, Message::id);
        Ok(messages)
    }

    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Message>> {
        let table = lock(&self.table);
        let mut messages: Vec<Message> = table
            .values()
            .filter(|message| message.project_id() == project)
            .cloned()
            .collect();
        messages.sort_by(|left, right| {
            right
                .created_at()
                .cmp(&left.created_at())
                .then_with(|| right.id().cmp(&left.id()))
        });
        messages.truncate(limit);
        messages.reverse();
        Ok(messages)
    }
}

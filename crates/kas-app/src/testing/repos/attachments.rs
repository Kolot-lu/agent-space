//! In-memory [`AttachmentRepo`](crate::ports::AttachmentRepo).

use crate::AppResult;
use crate::ports::AttachmentRepo;
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{Attachment, AttachmentId, ProjectId};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory attachment record store.
#[derive(Default)]
pub struct InMemoryAttachmentRepo {
    rows: Mutex<HashMap<AttachmentId, Attachment>>,
}

impl InMemoryAttachmentRepo {
    /// Empty attachment store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl AttachmentRepo for InMemoryAttachmentRepo {
    async fn save(&self, attachment: &Attachment) -> AppResult<()> {
        lock(&self.rows).insert(attachment.id(), attachment.clone());
        Ok(())
    }

    async fn get(&self, id: AttachmentId) -> AppResult<Option<Attachment>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn list_by_project(
        &self,
        project: ProjectId,
        limit: usize,
    ) -> AppResult<Vec<Attachment>> {
        let rows = lock(&self.rows);
        let mut items: Vec<Attachment> = rows
            .values()
            .filter(|attachment| attachment.project() == project)
            .cloned()
            .collect();
        sort_by_created_then_id(&mut items, Attachment::created_at, Attachment::id);
        items.reverse();
        items.truncate(limit);
        Ok(items)
    }

    async fn find_by_hash(
        &self,
        project: ProjectId,
        sha256: &str,
    ) -> AppResult<Option<Attachment>> {
        let rows = lock(&self.rows);
        let mut matches: Vec<Attachment> = rows
            .values()
            .filter(|attachment| attachment.project() == project && attachment.sha256() == sha256)
            .cloned()
            .collect();
        sort_by_created_then_id(&mut matches, Attachment::created_at, Attachment::id);
        Ok(matches.into_iter().next())
    }
}

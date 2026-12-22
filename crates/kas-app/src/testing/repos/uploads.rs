//! In-memory [`UploadRepo`](crate::ports::UploadRepo).

use crate::AppResult;
use crate::ports::{UploadRecord, UploadRepo};
use crate::testing::util::lock;
use kas_domain::{ProjectId, UploadId};
use std::collections::HashMap;
use std::sync::Mutex;
use time::OffsetDateTime;

/// In-memory unfinished-upload rows.
#[derive(Default)]
pub struct InMemoryUploadRepo {
    rows: Mutex<HashMap<UploadId, UploadRecord>>,
}

impl InMemoryUploadRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl UploadRepo for InMemoryUploadRepo {
    async fn save(&self, upload: &UploadRecord) -> AppResult<()> {
        lock(&self.rows).insert(upload.id, upload.clone());
        Ok(())
    }

    async fn get(&self, id: UploadId) -> AppResult<Option<UploadRecord>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn find_open(
        &self,
        project: ProjectId,
        sha256: &str,
        size: u64,
    ) -> AppResult<Option<UploadRecord>> {
        let rows = lock(&self.rows);
        Ok(rows
            .values()
            .filter(|row| row.project == project && row.sha256 == sha256 && row.size == size)
            .min_by_key(|row| (row.updated_at, row.id))
            .cloned())
    }

    async fn set_received(
        &self,
        id: UploadId,
        received: u64,
        updated_at: OffsetDateTime,
    ) -> AppResult<()> {
        if let Some(row) = lock(&self.rows).get_mut(&id) {
            row.received = received;
            row.updated_at = updated_at;
        }
        Ok(())
    }

    async fn delete(&self, id: UploadId) -> AppResult<()> {
        lock(&self.rows).remove(&id);
        Ok(())
    }

    async fn stale(&self, older_than: OffsetDateTime) -> AppResult<Vec<UploadRecord>> {
        let mut rows: Vec<UploadRecord> = lock(&self.rows)
            .values()
            .filter(|row| row.updated_at < older_than)
            .cloned()
            .collect();
        rows.sort_by_key(|row| (row.updated_at, row.id));
        Ok(rows)
    }
}

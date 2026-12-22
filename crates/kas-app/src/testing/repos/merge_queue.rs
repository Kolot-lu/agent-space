//! In-memory [`MergeQueueRepo`].

use crate::ports::MergeQueueRepo;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{MergeEntry, MergeEntryId, ProjectId};
use std::collections::HashMap;
use std::sync::Mutex;
use time::OffsetDateTime;

/// In-memory merge-queue store.
#[derive(Default)]
pub struct FakeMergeQueueRepo {
    rows: Mutex<HashMap<MergeEntryId, MergeEntry>>,
}

impl FakeMergeQueueRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn put(&self, entry: &MergeEntry, must_exist: bool) -> AppResult<()> {
        let mut rows = lock(&self.rows);
        let exists = rows.contains_key(&entry.id());
        if must_exist && !exists {
            return Err(AppError::NotFound {
                entity: "merge_entry",
                id: entry.id().to_string(),
            });
        }
        if !must_exist && exists {
            return Err(AppError::AlreadyExists {
                entity: "merge_entry",
                id: entry.id().to_string(),
            });
        }
        rows.insert(entry.id(), entry.clone());
        Ok(())
    }

    fn sorted(entries: impl Iterator<Item = MergeEntry>) -> Vec<MergeEntry> {
        let mut rows: Vec<MergeEntry> = entries.collect();
        rows.sort_by(|left, right| {
            left.queued_at()
                .cmp(&right.queued_at())
                .then_with(|| left.id().cmp(&right.id()))
        });
        rows
    }
}

#[async_trait::async_trait]
impl MergeQueueRepo for FakeMergeQueueRepo {
    async fn insert(&self, entry: &MergeEntry) -> AppResult<()> {
        self.put(entry, false)
    }

    async fn update(&self, entry: &MergeEntry) -> AppResult<()> {
        self.put(entry, true)
    }

    async fn get(&self, id: MergeEntryId) -> AppResult<Option<MergeEntry>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn list_project(&self, project: ProjectId) -> AppResult<Vec<MergeEntry>> {
        Ok(Self::sorted(
            lock(&self.rows)
                .values()
                .filter(|entry| entry.project() == project)
                .cloned(),
        ))
    }

    async fn list_active(&self) -> AppResult<Vec<MergeEntry>> {
        Ok(Self::sorted(
            lock(&self.rows)
                .values()
                .filter(|entry| !entry.step().is_final())
                .cloned(),
        ))
    }

    async fn delete_finished_before(&self, cutoff: OffsetDateTime) -> AppResult<u32> {
        let mut rows = lock(&self.rows);
        let before = rows.len();
        rows.retain(|_, entry| !(entry.step().is_final() && entry.updated_at() < cutoff));
        Ok(u32::try_from(before.saturating_sub(rows.len())).unwrap_or(u32::MAX))
    }
}

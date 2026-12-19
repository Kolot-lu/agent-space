//! In-memory [`MemoryRepo`](crate::ports::MemoryRepo).

use crate::AppResult;
use crate::ports::{MemoryRepo, RecordFilter};
use crate::testing::util::lock;
use kas_domain::{MemoryRecord, MemoryRecordId, ProjectId, RecordLink};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory memory-record store.
#[derive(Default)]
pub struct InMemoryMemoryRepo {
    rows: Mutex<HashMap<MemoryRecordId, MemoryRecord>>,
}

impl InMemoryMemoryRepo {
    /// Empty record store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl MemoryRepo for InMemoryMemoryRepo {
    async fn save(&self, record: &MemoryRecord) -> AppResult<()> {
        lock(&self.rows).insert(record.id(), record.clone());
        Ok(())
    }

    async fn get(&self, id: MemoryRecordId) -> AppResult<Option<MemoryRecord>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn list(
        &self,
        project: ProjectId,
        filter: &RecordFilter,
    ) -> AppResult<Vec<MemoryRecord>> {
        let rows = lock(&self.rows);
        let mut items: Vec<MemoryRecord> = rows
            .values()
            .filter(|record| record.project() == project && matches_filter(record, filter))
            .cloned()
            .collect();
        items.sort_by(|left, right| {
            right
                .created_at()
                .cmp(&left.created_at())
                .then_with(|| right.id().cmp(&left.id()))
        });
        items.truncate(filter.limit);
        Ok(items)
    }
}

fn matches_filter(record: &MemoryRecord, filter: &RecordFilter) -> bool {
    if !filter.kinds.is_empty() && !filter.kinds.contains(&record.kind()) {
        return false;
    }
    if !filter.statuses.is_empty() && !filter.statuses.contains(&record.status()) {
        return false;
    }
    if let Some(tag) = &filter.tag {
        let tag = tag.to_ascii_lowercase();
        if !record.tags().iter().any(|item| item == &tag) {
            return false;
        }
    }
    if let Some(prefix) = &filter.path_prefix {
        let hit = record.links().iter().any(|link| match link {
            RecordLink::Path(path) => path.starts_with(prefix),
            RecordLink::Task(_) | RecordLink::Record(_) => false,
        });
        if !hit {
            return false;
        }
    }
    true
}

//! In-memory [`ContextSnapshotRepo`].

use crate::AppResult;
use crate::ports::{ContextSnapshot, ContextSnapshotRepo};
use crate::testing::util::lock;
use kas_domain::TaskId;
use std::sync::Mutex;

/// In-memory append-only snapshot store.
#[derive(Default)]
pub struct FakeContextSnapshotRepo {
    rows: Mutex<Vec<ContextSnapshot>>,
}

impl FakeContextSnapshotRepo {
    /// Empty snapshot store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl ContextSnapshotRepo for FakeContextSnapshotRepo {
    async fn save(&self, snapshot: &ContextSnapshot) -> AppResult<()> {
        lock(&self.rows).push(snapshot.clone());
        Ok(())
    }

    async fn latest(&self, task: TaskId) -> AppResult<Option<ContextSnapshot>> {
        let rows = lock(&self.rows);
        Ok(rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.task == task)
            .max_by(|(left_i, left), (right_i, right)| {
                left.delivered_at
                    .cmp(&right.delivered_at)
                    .then_with(|| left_i.cmp(right_i))
            })
            .map(|(_, row)| row.clone()))
    }
}

//! In-memory [`ReviewRepo`].

use crate::AppResult;
use crate::ports::ReviewRepo;
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{ProjectId, ReviewId, ReviewState, TaskId, TaskReviewRecord};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory review store.
#[derive(Default)]
pub struct FakeReviewRepo {
    rows: Mutex<HashMap<ReviewId, TaskReviewRecord>>,
}

impl FakeReviewRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops every review of `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.rows).retain(|_, record| record.project() != project);
    }

    fn matching(&self, keep: impl Fn(&TaskReviewRecord) -> bool) -> Vec<TaskReviewRecord> {
        let mut rows: Vec<TaskReviewRecord> = lock(&self.rows)
            .values()
            .filter(|record| keep(record))
            .cloned()
            .collect();
        sort_by_created_then_id(
            &mut rows,
            TaskReviewRecord::requested_at,
            TaskReviewRecord::id,
        );
        rows
    }
}

#[async_trait::async_trait]
impl ReviewRepo for FakeReviewRepo {
    async fn save(&self, record: &TaskReviewRecord) -> AppResult<()> {
        lock(&self.rows).insert(record.id(), record.clone());
        Ok(())
    }

    async fn get(&self, id: ReviewId) -> AppResult<Option<TaskReviewRecord>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn latest_for_task(&self, task: TaskId) -> AppResult<Option<TaskReviewRecord>> {
        let rows = self.matching(|record| record.task() == task);
        Ok(rows.into_iter().next_back())
    }

    async fn next_pending(&self, project: ProjectId) -> AppResult<Option<TaskReviewRecord>> {
        let rows = self.matching(|record| {
            record.project() == project && matches!(record.state(), ReviewState::Pending)
        });
        Ok(rows.into_iter().next())
    }

    async fn running(&self, project: ProjectId) -> AppResult<Option<TaskReviewRecord>> {
        let rows = self.matching(|record| {
            record.project() == project && matches!(record.state(), ReviewState::Running { .. })
        });
        Ok(rows.into_iter().next())
    }

    async fn list_for_task(&self, task: TaskId) -> AppResult<Vec<TaskReviewRecord>> {
        Ok(self.matching(|record| record.task() == task))
    }
}

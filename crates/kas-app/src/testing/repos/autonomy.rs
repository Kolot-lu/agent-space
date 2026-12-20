//! In-memory [`AutonomyRepo`].

use crate::AppResult;
use crate::ports::AutonomyRepo;
use crate::testing::util::lock;
use kas_domain::{AutonomyPolicy, AutonomyState, ProjectId};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory autonomy store.
#[derive(Default)]
pub struct InMemoryAutonomyRepo {
    rows: Mutex<HashMap<ProjectId, (AutonomyPolicy, AutonomyState)>>,
}

impl InMemoryAutonomyRepo {
    /// Empty autonomy store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops the row for `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.rows).remove(&project);
    }
}

#[async_trait::async_trait]
impl AutonomyRepo for InMemoryAutonomyRepo {
    async fn get(&self, project: ProjectId) -> AppResult<Option<(AutonomyPolicy, AutonomyState)>> {
        Ok(lock(&self.rows).get(&project).cloned())
    }

    async fn save(
        &self,
        project: ProjectId,
        policy: &AutonomyPolicy,
        state: &AutonomyState,
    ) -> AppResult<()> {
        lock(&self.rows).insert(project, (policy.clone(), state.clone()));
        Ok(())
    }
}

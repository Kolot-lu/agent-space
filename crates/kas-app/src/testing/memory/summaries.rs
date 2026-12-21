//! In-memory [`SummaryRepo`](crate::ports::SummaryRepo).

use crate::AppResult;
use crate::ports::SummaryRepo;
use crate::testing::util::lock;
use kas_domain::{ModuleSummary, ProjectId, RepoId};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory summary store keyed by `(project, repo, path)`.
#[derive(Default)]
pub struct InMemorySummaryRepo {
    rows: Mutex<HashMap<(ProjectId, RepoId, String), ModuleSummary>>,
}

impl InMemorySummaryRepo {
    /// Empty summary store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl SummaryRepo for InMemorySummaryRepo {
    async fn save(&self, summary: &ModuleSummary) -> AppResult<()> {
        lock(&self.rows).insert(
            (summary.project, summary.repo, summary.path.clone()),
            summary.clone(),
        );
        Ok(())
    }

    async fn get(
        &self,
        project: ProjectId,
        repo: RepoId,
        path: &str,
    ) -> AppResult<Option<ModuleSummary>> {
        Ok(lock(&self.rows)
            .get(&(project, repo, path.to_owned()))
            .cloned())
    }
}

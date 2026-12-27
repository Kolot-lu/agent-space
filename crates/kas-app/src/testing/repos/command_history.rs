//! In-memory [`CommandHistoryRepo`].

use crate::AppResult;
use crate::ports::{COMMAND_HISTORY_KEEP, COMMAND_HISTORY_MAX_AGE, CommandHistoryRepo, RunSample};
use crate::testing::util::lock;
use kas_domain::ProjectId;
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory run costs.
#[derive(Default)]
pub struct InMemoryCommandHistory {
    rows: Mutex<HashMap<(ProjectId, String), Vec<RunSample>>>,
}

impl InMemoryCommandHistory {
    /// Number of kept runs over all commands.
    #[must_use]
    pub fn len(&self) -> usize {
        lock(&self.rows).values().map(Vec::len).sum()
    }

    /// Whether nothing was recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[async_trait::async_trait]
impl CommandHistoryRepo for InMemoryCommandHistory {
    async fn recent(&self, project: ProjectId, signature: &str) -> AppResult<Vec<RunSample>> {
        Ok(lock(&self.rows)
            .get(&(project, signature.to_owned()))
            .cloned()
            .unwrap_or_default())
    }

    async fn record(
        &self,
        project: ProjectId,
        signature: &str,
        sample: RunSample,
    ) -> AppResult<()> {
        let mut rows = lock(&self.rows);
        let kept = rows.entry((project, signature.to_owned())).or_default();
        kept.insert(0, sample);
        kept.truncate(COMMAND_HISTORY_KEEP);
        for runs in rows.values_mut() {
            runs.retain(|run| sample.at - run.at <= COMMAND_HISTORY_MAX_AGE);
        }
        Ok(())
    }
}

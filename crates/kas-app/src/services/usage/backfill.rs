//! One-shot ledger backfill from the event log.

use super::UsageService;
use super::scan::usage_events;
use crate::AppResult;
use kas_domain::ProjectId;
use time::OffsetDateTime;

impl UsageService {
    /// Writes ledger rows from `Usage` events when the project has none. Returns rows written.
    ///
    /// # Errors
    /// Storage failures while reading events or appending rows.
    pub async fn backfill(&self, project: ProjectId) -> AppResult<u64> {
        crate::services::lookup::load_project(&self.deps, project).await?;
        if self.repo.has_entries(project).await? {
            return Ok(0);
        }
        let hits = usage_events(&self.deps, project, OffsetDateTime::UNIX_EPOCH).await?;
        let mut written = 0_u64;
        for hit in hits {
            let task = super::assigned_task(&self.deps, &hit.agent).await?;
            let entry = kas_domain::UsageEntry::new(
                hit.at,
                hit.agent.project_id(),
                hit.agent.id(),
                task,
                hit.agent.role().clone(),
                (
                    hit.agent.model().provider.clone(),
                    hit.agent.model().model.as_str().to_owned(),
                ),
                hit.tokens,
            );
            self.repo.append(&entry).await?;
            written = written.saturating_add(1);
        }
        Ok(written)
    }
}

//! In-memory [`ReportRepo`] and [`FeedRepo`].

use crate::AppResult;
use crate::ports::{FeedRepo, ReportRepo};
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{AgentId, FeedEntry, FeedEntryId, ProjectId, Report, ReportId, TaskId};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory report store.
#[derive(Default)]
pub struct InMemoryReportRepo {
    rows: Mutex<HashMap<ReportId, Report>>,
}

impl InMemoryReportRepo {
    /// Empty report store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops every report of `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.rows).retain(|_, report| report.project() != project);
    }
}

#[async_trait::async_trait]
impl ReportRepo for InMemoryReportRepo {
    async fn save(&self, report: &Report) -> AppResult<()> {
        lock(&self.rows).insert(report.id(), report.clone());
        Ok(())
    }

    async fn get(&self, id: ReportId) -> AppResult<Option<Report>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Report>> {
        let mut items = collect_reports(&self.rows, |report| report.project() == project, false);
        items.truncate(limit);
        Ok(items)
    }

    async fn list_by_task(&self, task: TaskId) -> AppResult<Vec<Report>> {
        Ok(collect_reports(
            &self.rows,
            |report| report.task() == Some(task),
            true,
        ))
    }

    async fn latest_by_agent(&self, agent: AgentId) -> AppResult<Option<Report>> {
        Ok(
            collect_reports(&self.rows, |report| report.agent() == agent, false)
                .into_iter()
                .next(),
        )
    }
}

fn collect_reports(
    rows: &Mutex<HashMap<ReportId, Report>>,
    keep: impl Fn(&Report) -> bool,
    oldest_first: bool,
) -> Vec<Report> {
    let mut items: Vec<Report> = lock(rows)
        .values()
        .filter(|report| keep(report))
        .cloned()
        .collect();
    sort_by_created_then_id(&mut items, Report::created_at, Report::id);
    if !oldest_first {
        items.reverse();
    }
    items
}

/// In-memory feed store.
#[derive(Default)]
pub struct InMemoryFeedRepo {
    rows: Mutex<HashMap<FeedEntryId, FeedEntry>>,
}

impl InMemoryFeedRepo {
    /// Empty feed store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops every feed entry of `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.rows).retain(|_, entry| entry.project() != project);
    }
}

#[async_trait::async_trait]
impl FeedRepo for InMemoryFeedRepo {
    async fn append(&self, entry: &FeedEntry) -> AppResult<()> {
        lock(&self.rows).insert(entry.id(), entry.clone());
        Ok(())
    }

    async fn list(
        &self,
        project: ProjectId,
        before: Option<FeedEntryId>,
        limit: usize,
    ) -> AppResult<Vec<FeedEntry>> {
        let rows = lock(&self.rows);
        let cursor = before.and_then(|id| rows.get(&id).cloned());
        let mut items: Vec<FeedEntry> = rows
            .values()
            .filter(|entry| entry.project() == project)
            .filter(|entry| match &cursor {
                Some(cut) => (entry.at(), entry.id()) < (cut.at(), cut.id()),
                None => before.is_none(),
            })
            .cloned()
            .collect();
        sort_by_created_then_id(&mut items, FeedEntry::at, FeedEntry::id);
        items.reverse();
        items.truncate(limit);
        Ok(items)
    }
}

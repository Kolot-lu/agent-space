//! Memory service shell: dependencies, report types and the status view.
//!
//! Use cases live in sibling modules as extra `impl MemoryService` blocks.

use super::MemoryDeps;
use super::lookup_project;
use super::summaries::{Refusals, SummaryQueue};
use crate::ports::{EmbedderStatus, PlanRepo, RecordFilter};
use crate::services::lock;
use crate::{AppResult, Deps};
use kas_domain::ProjectId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use time::OffsetDateTime;

/// Project memory use cases: indexing, embedding queue, search, records and views.
pub struct MemoryService {
    pub(super) deps: Deps,
    pub(super) memory: MemoryDeps,
    last_indexed: Mutex<HashMap<ProjectId, OffsetDateTime>>,
    pub(super) summaries_queue: SummaryQueue,
    pub(super) summaries_refused: Refusals,
    pub(super) plans: Option<Arc<dyn PlanRepo>>,
}

/// Outcome of one incremental code-map refresh (`MemoryService::refresh_index`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IndexReport {
    /// Files parsed and saved in this run (new or changed blob).
    pub files_indexed: u64,
    /// Files dropped because they are no longer tracked.
    pub files_removed: u64,
    /// Files skipped because their blob hash did not change.
    pub files_unchanged: u64,
    /// Files that could not be indexed or saved; they are retried on the next run.
    pub files_failed: u64,
    /// Symbols saved in this run.
    pub symbols: u64,
    /// Wall time of the run in milliseconds.
    pub took_ms: u64,
}

/// Size and health of a project's memory.
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryStatus {
    /// Indexed files.
    pub files: u64,
    /// Indexed symbols.
    pub symbols: u64,
    /// Authored records of any status.
    pub records: u64,
    /// `(embedded, total)` chunks for the current embed model.
    pub vectors: (u64, u64),
    /// Embedding model state.
    pub embedder: EmbedderStatus,
    /// End of the last successful index refresh since the daemon started.
    pub last_indexed_at: Option<OffsetDateTime>,
}

impl MemoryService {
    /// Builds the service over the shared and memory dependency bundles.
    #[must_use]
    pub fn new(deps: Deps, memory: MemoryDeps) -> Self {
        Self {
            deps,
            memory,
            last_indexed: Mutex::new(HashMap::new()),
            summaries_queue: SummaryQueue::new(),
            summaries_refused: Refusals::default(),
            plans: None,
        }
    }

    /// Indexes plan nodes, phases and task specs into search. Without this, [`Self::index_plan`]
    /// is a no-op.
    #[must_use]
    pub fn with_plans(mut self, plans: Arc<dyn PlanRepo>) -> Self {
        self.plans = Some(plans);
        self
    }

    /// Counts files, symbols, records and vectors of `project`.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or port failures.
    pub async fn status(&self, project: ProjectId) -> AppResult<MemoryStatus> {
        lookup_project(&self.deps, project).await?;
        let files = self.memory.code_map.files(project).await?;
        let symbols = files.iter().map(|file| file.symbols.len()).sum::<usize>();
        let records = self
            .memory
            .records
            .list(project, &all_records())
            .await?
            .len();
        let model = self.memory.embedder.model();
        let vectors = self.memory.search.coverage(project, &model).await?;
        Ok(MemoryStatus {
            files: count(files.len()),
            symbols: count(symbols),
            records: count(records),
            vectors,
            embedder: self.memory.embedder.status().await,
            last_indexed_at: self.last_indexed(project),
        })
    }

    /// Embedded and total chunks of `project` for the current model. Unlike
    /// [`Self::status`] it loads no files, so it is cheap enough to poll while embedding.
    ///
    /// # Errors
    /// Returns port failures.
    pub async fn vector_coverage(&self, project: ProjectId) -> AppResult<(u64, u64)> {
        let model = self.memory.embedder.model();
        self.memory.search.coverage(project, &model).await
    }

    fn last_indexed(&self, project: ProjectId) -> Option<OffsetDateTime> {
        lock(&self.last_indexed).get(&project).copied()
    }

    /// Records the end of a successful index refresh for `project`.
    pub(super) fn mark_indexed(&self, project: ProjectId, at: OffsetDateTime) {
        lock(&self.last_indexed).insert(project, at);
    }
}

fn all_records() -> RecordFilter {
    RecordFilter {
        kinds: Vec::new(),
        statuses: Vec::new(),
        tag: None,
        path_prefix: None,
        limit: usize::MAX,
    }
}

fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

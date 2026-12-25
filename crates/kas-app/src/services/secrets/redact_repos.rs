//! Store decorators that mask secret values on write.

use super::redaction::{SecretRedaction, mask_owned};
use crate::AppResult;
use crate::ports::{EventLog, FeedRepo, MemoryRepo, RecordFilter, ReportRepo};
use kas_domain::{
    AgentEvent, AgentEventKind, AgentId, FeedEntry, FeedEntryId, MemoryRecord, MemoryRecordId,
    ProjectId, Redactor, Report, ReportId, TaskId,
};
use std::sync::Arc;
use time::OffsetDateTime;

async fn project_redactor(
    redaction: &SecretRedaction,
    project: ProjectId,
) -> AppResult<Arc<Redactor>> {
    redaction.ensure(project).await
}

async fn mask_clone<T>(redaction: &SecretRedaction, project: ProjectId, value: &T) -> AppResult<T>
where
    T: Clone + MapSecretText,
{
    let redactor = project_redactor(redaction, project).await?;
    Ok(value
        .clone()
        .map_secret_text(|text| mask_owned(&redactor, text)))
}

/// Whether `kind` has any non-empty text to mask. Events without text (status changes,
/// session closed) never wait for the vault.
fn carries_text(kind: &AgentEventKind) -> bool {
    let mut any = false;
    let _ = kind.clone().map_text(|text| {
        any |= !text.is_empty();
        text
    });
    any
}

trait MapSecretText {
    fn map_secret_text(self, f: impl FnMut(String) -> String) -> Self;
}

impl MapSecretText for Report {
    fn map_secret_text(self, f: impl FnMut(String) -> String) -> Self {
        self.map_text(f)
    }
}

impl MapSecretText for MemoryRecord {
    fn map_secret_text(self, f: impl FnMut(String) -> String) -> Self {
        self.map_text(f)
    }
}

/// Event log that masks text fields on append. Reads stay unchanged.
pub struct RedactingEventLog {
    inner: Arc<dyn EventLog>,
    redaction: Arc<SecretRedaction>,
}

impl RedactingEventLog {
    /// Wraps `inner`.
    #[must_use]
    pub fn new(inner: Arc<dyn EventLog>, redaction: Arc<SecretRedaction>) -> Self {
        Self { inner, redaction }
    }
}

#[async_trait::async_trait]
impl EventLog for RedactingEventLog {
    async fn append(
        &self,
        agent: AgentId,
        at: OffsetDateTime,
        kind: AgentEventKind,
    ) -> AppResult<AgentEvent> {
        let kind = match self.redaction.project_of(agent).await? {
            Some(project) if carries_text(&kind) => {
                let redactor = project_redactor(&self.redaction, project).await?;
                kind.map_text(|text| mask_owned(&redactor, text))
            }
            _ => kind,
        };
        self.inner.append(agent, at, kind).await
    }

    async fn tail(
        &self,
        agent: AgentId,
        after_seq: u64,
        limit: usize,
    ) -> AppResult<Vec<AgentEvent>> {
        self.inner.tail(agent, after_seq, limit).await
    }

    async fn last_seq(&self, agent: AgentId) -> AppResult<Option<u64>> {
        self.inner.last_seq(agent).await
    }
}

/// Report store that masks text fields on save.
pub struct RedactingReportRepo {
    inner: Arc<dyn ReportRepo>,
    redaction: Arc<SecretRedaction>,
}

impl RedactingReportRepo {
    /// Wraps `inner`.
    #[must_use]
    pub fn new(inner: Arc<dyn ReportRepo>, redaction: Arc<SecretRedaction>) -> Self {
        Self { inner, redaction }
    }
}

#[async_trait::async_trait]
impl ReportRepo for RedactingReportRepo {
    async fn save(&self, report: &Report) -> AppResult<()> {
        self.inner
            .save(&mask_clone(&self.redaction, report.project(), report).await?)
            .await
    }

    async fn get(&self, id: ReportId) -> AppResult<Option<Report>> {
        self.inner.get(id).await
    }

    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Report>> {
        self.inner.list_by_project(project, limit).await
    }

    async fn list_by_task(&self, task: TaskId) -> AppResult<Vec<Report>> {
        self.inner.list_by_task(task).await
    }

    async fn latest_by_agent(&self, agent: AgentId) -> AppResult<Option<Report>> {
        self.inner.latest_by_agent(agent).await
    }
}

/// Feed store that masks text on append.
pub struct RedactingFeedRepo {
    inner: Arc<dyn FeedRepo>,
    redaction: Arc<SecretRedaction>,
}

impl RedactingFeedRepo {
    /// Wraps `inner`.
    #[must_use]
    pub fn new(inner: Arc<dyn FeedRepo>, redaction: Arc<SecretRedaction>) -> Self {
        Self { inner, redaction }
    }
}

#[async_trait::async_trait]
impl FeedRepo for RedactingFeedRepo {
    async fn append(&self, entry: &FeedEntry) -> AppResult<()> {
        let redactor = project_redactor(&self.redaction, entry.project()).await?;
        let masked = entry.clone().map_text(|text| mask_owned(&redactor, text));
        self.inner.append(&masked).await
    }

    async fn list(
        &self,
        project: ProjectId,
        before: Option<FeedEntryId>,
        limit: usize,
    ) -> AppResult<Vec<FeedEntry>> {
        self.inner.list(project, before, limit).await
    }
}

/// Memory store that masks text fields on save.
pub struct RedactingMemoryRepo {
    inner: Arc<dyn MemoryRepo>,
    redaction: Arc<SecretRedaction>,
}

impl RedactingMemoryRepo {
    /// Wraps `inner`.
    #[must_use]
    pub fn new(inner: Arc<dyn MemoryRepo>, redaction: Arc<SecretRedaction>) -> Self {
        Self { inner, redaction }
    }
}

#[async_trait::async_trait]
impl MemoryRepo for RedactingMemoryRepo {
    async fn save(&self, record: &MemoryRecord) -> AppResult<()> {
        self.inner
            .save(&mask_clone(&self.redaction, record.project(), record).await?)
            .await
    }

    async fn get(&self, id: MemoryRecordId) -> AppResult<Option<MemoryRecord>> {
        self.inner.get(id).await
    }

    async fn list(
        &self,
        project: ProjectId,
        filter: &RecordFilter,
    ) -> AppResult<Vec<MemoryRecord>> {
        self.inner.list(project, filter).await
    }
}

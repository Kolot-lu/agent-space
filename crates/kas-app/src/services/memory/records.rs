//! Authored records: `remember`, `supersede`, `retire`, `history`, `browse` and search chunks.

use super::{MemoryService, lookup_project};
use crate::ports::RecordFilter;
use crate::services::lookup::not_found;
use crate::{AppEvent, AppResult, ProjectScope};
use kas_domain::{
    Chunk, ChunkSource, MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, ProjectId, RecordLink,
    RecordStatus, SearchKind, Sender,
};

/// History chain length returned to the inspector.
const HISTORY_CAP: usize = 20;

impl MemoryService {
    /// Saves a new authored record and indexes its search chunk immediately.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, [`crate::AppError::Domain`] when the
    /// record fails validation, or port failures.
    pub async fn remember(
        &self,
        project: ProjectId,
        author: Sender,
        input: NewRecord,
    ) -> AppResult<MemoryRecord> {
        lookup_project(&self.deps, project).await?;
        let record = MemoryRecord::new(
            MemoryRecordId::from_uuid(self.deps.ids.next_uuid()),
            project,
            author,
            input,
            self.deps.clock.now(),
        )?;
        self.require_links(project, record.links()).await?;
        let record = persist_indexed(
            &self.deps,
            &*self.memory.records,
            &*self.memory.search,
            record,
        )
        .await?;
        self.publish_changed(project);
        Ok(record)
    }

    /// Replaces a live record with a successor that has a new body.
    ///
    /// The old chunk stays in the index; search drops it because the record is no longer live.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the record is missing or belongs to another project,
    /// [`crate::AppError::Domain`] when the new body or transition is invalid, or port failures.
    pub async fn supersede(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        body: String,
        author: Sender,
    ) -> AppResult<MemoryRecord> {
        lookup_project(&self.deps, project).await?;
        let mut old = self.load_owned_record(project, id).await?;
        let successor = old.successor(
            MemoryRecordId::from_uuid(self.deps.ids.next_uuid()),
            body,
            author,
            self.deps.clock.now(),
        )?;
        let successor = persist_indexed(
            &self.deps,
            &*self.memory.records,
            &*self.memory.search,
            successor,
        )
        .await?;
        old.mark_superseded(successor.id())?;
        self.memory.records.save(&old).await?;
        self.publish_changed(project);
        Ok(successor)
    }

    /// Loads one record of `project`.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the record is missing or belongs to another project,
    /// or storage failures.
    pub async fn record(&self, project: ProjectId, id: MemoryRecordId) -> AppResult<MemoryRecord> {
        lookup_project(&self.deps, project).await?;
        self.load_owned_record(project, id).await
    }

    /// Withdraws an active or proposed record and publishes [`AppEvent::MemoryChanged`].
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the record is missing or belongs to another project,
    /// [`crate::AppError::Domain`] when the transition is invalid, or port failures.
    pub async fn retire(&self, project: ProjectId, id: MemoryRecordId) -> AppResult<MemoryRecord> {
        lookup_project(&self.deps, project).await?;
        let mut record = self.load_owned_record(project, id).await?;
        record.retire()?;
        self.memory.records.save(&record).await?;
        self.publish_changed(project);
        Ok(record)
    }

    /// The record plus its predecessors via `supersedes`, newest first, capped at 20.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the record is missing or belongs to another project,
    /// or storage failures.
    pub async fn history(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
    ) -> AppResult<Vec<MemoryRecord>> {
        lookup_project(&self.deps, project).await?;
        let mut chain = Vec::new();
        let mut next = Some(id);
        while let Some(current) = next {
            if chain.len() == HISTORY_CAP {
                break;
            }
            let record = self.load_owned_record(project, current).await?;
            next = record.supersedes();
            chain.push(record);
        }
        Ok(chain)
    }

    /// Live records of `project`, newest first. Empty `kinds` means every record kind.
    /// Symbol, summary and plan kinds are ignored; a filter of only those kinds yields no rows.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or storage failures.
    pub async fn browse(
        &self,
        project: ProjectId,
        kinds: &[SearchKind],
        limit: usize,
    ) -> AppResult<Vec<MemoryRecord>> {
        lookup_project(&self.deps, project).await?;
        let Some(record_kinds) = browse_kinds(kinds) else {
            return Ok(Vec::new());
        };
        self.memory
            .records
            .list(
                project,
                &RecordFilter {
                    kinds: record_kinds,
                    statuses: vec![RecordStatus::Active],
                    tag: None,
                    path_prefix: None,
                    limit,
                },
            )
            .await
    }

    pub(in crate::services::memory) async fn load_owned_record(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
    ) -> AppResult<MemoryRecord> {
        let record = not_found(
            "memory record",
            id.to_string(),
            self.memory.records.get(id).await?,
        )?;
        ProjectScope::Project(project).check(record)
    }

    async fn require_links(&self, project: ProjectId, links: &[RecordLink]) -> AppResult<()> {
        let scope = ProjectScope::Project(project);
        for link in links {
            match link {
                RecordLink::Task(id) => {
                    let task = not_found("task", id.to_string(), self.deps.tasks.get(*id).await?)?;
                    scope.check_ref(&task)?;
                }
                RecordLink::Record(id) => {
                    let record = not_found(
                        "memory record",
                        id.to_string(),
                        self.memory.records.get(*id).await?,
                    )?;
                    scope.check_ref(&record)?;
                }
                RecordLink::Path(_) => {}
            }
        }
        Ok(())
    }

    fn publish_changed(&self, project: ProjectId) {
        self.deps.bus.publish(AppEvent::MemoryChanged { project });
    }
}

/// Saves `record` and refreshes its search chunk on the shared memory path.
pub(crate) async fn persist_indexed(
    deps: &crate::Deps,
    records: &dyn crate::ports::MemoryRepo,
    search: &dyn crate::ports::SearchIndex,
    record: MemoryRecord,
) -> AppResult<MemoryRecord> {
    let record = crate::services::secrets::mask_record(deps, record).await?;
    records.save(&record).await?;
    search
        .upsert_chunks(record.project(), &[record_chunk(&record)])
        .await?;
    Ok(record)
}

fn record_chunk(record: &MemoryRecord) -> Chunk {
    Chunk {
        key: format!("rec:{}", record.id()),
        kind: SearchKind::from(record.kind()),
        source: ChunkSource::Record(record.id()),
        path: first_path(record),
        repo: None,
        title: record.title().to_owned(),
        text: record_text(record),
    }
}

pub(in crate::services::memory) fn first_path(record: &MemoryRecord) -> Option<String> {
    record.links().iter().find_map(|link| match link {
        RecordLink::Path(path) => Some(path.clone()),
        RecordLink::Task(_) | RecordLink::Record(_) => None,
    })
}

fn browse_kinds(kinds: &[SearchKind]) -> Option<Vec<MemoryKind>> {
    if kinds.is_empty() {
        return Some(Vec::new());
    }
    let mapped: Vec<MemoryKind> = kinds
        .iter()
        .copied()
        .filter_map(SearchKind::record_kind)
        .collect();
    if mapped.is_empty() {
        None
    } else {
        Some(mapped)
    }
}

fn record_text(record: &MemoryRecord) -> String {
    let tags = record.tags().join(" ");
    if tags.is_empty() {
        record.body().to_owned()
    } else {
        format!("{}\n{tags}", record.body())
    }
}

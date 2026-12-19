//! Authored records: `remember`, `supersede`, `record` and their search chunks.

use super::{MemoryService, lookup_project};
use crate::services::lookup::not_found;
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{
    Chunk, ChunkSource, MemoryRecord, MemoryRecordId, NewRecord, ProjectId, RecordLink, SearchKind,
    Sender,
};

impl MemoryService {
    /// Saves a new authored record and indexes its search chunk immediately.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project, [`AppError::Domain`] when the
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
        self.memory.records.save(&record).await?;
        self.upsert_record_chunk(project, &record).await?;
        self.publish_changed(project);
        Ok(record)
    }

    /// Replaces a live record with a successor that has a new body.
    ///
    /// The old chunk stays in the index; search drops it because the record is no longer live.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the record is missing or belongs to another project,
    /// [`AppError::Domain`] when the new body or transition is invalid, or port failures.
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
        self.memory.records.save(&successor).await?;
        old.mark_superseded(successor.id())?;
        self.memory.records.save(&old).await?;
        self.upsert_record_chunk(project, &successor).await?;
        self.publish_changed(project);
        Ok(successor)
    }

    /// Loads one record of `project`.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the record is missing or belongs to another project,
    /// or storage failures.
    pub async fn record(&self, project: ProjectId, id: MemoryRecordId) -> AppResult<MemoryRecord> {
        lookup_project(&self.deps, project).await?;
        self.load_owned_record(project, id).await
    }

    async fn load_owned_record(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
    ) -> AppResult<MemoryRecord> {
        let record = not_found(
            "memory record",
            id.to_string(),
            self.memory.records.get(id).await?,
        )?;
        if record.project() != project {
            return Err(AppError::NotFound {
                entity: "memory record",
                id: id.to_string(),
            });
        }
        Ok(record)
    }

    async fn upsert_record_chunk(
        &self,
        project: ProjectId,
        record: &MemoryRecord,
    ) -> AppResult<()> {
        self.memory
            .search
            .upsert_chunks(project, &[record_chunk(record)])
            .await
    }

    fn publish_changed(&self, project: ProjectId) {
        self.deps.bus.publish(AppEvent::MemoryChanged { project });
    }
}

fn record_chunk(record: &MemoryRecord) -> Chunk {
    Chunk {
        key: format!("rec:{}", record.id()),
        kind: SearchKind::from(record.kind()),
        source: ChunkSource::Record(record.id()),
        path: first_path(record),
        title: record.title().to_owned(),
        text: record_text(record),
    }
}

fn first_path(record: &MemoryRecord) -> Option<String> {
    record.links().iter().find_map(|link| match link {
        RecordLink::Path(path) => Some(path.clone()),
        RecordLink::Task(_) | RecordLink::Record(_) => None,
    })
}

fn record_text(record: &MemoryRecord) -> String {
    let tags = record.tags().join(" ");
    if tags.is_empty() {
        record.body().to_owned()
    } else {
        format!("{}\n{tags}", record.body())
    }
}

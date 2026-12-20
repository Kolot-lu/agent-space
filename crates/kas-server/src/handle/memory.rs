//! Memory status, semantic-search switch and record UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_domain::{NewRecord, Sender};
use kas_protocol::{CommandOutput, MemoryKind, MemoryRecordId, Outcome, ProjectId, SearchKind};

impl Handler {
    pub(super) async fn memory_status(&self, project_id: ProjectId) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.memory.status(id).await {
                Ok(status) => Outcome::Success {
                    output: CommandOutput::MemoryStatus {
                        status: mapping::memory_status(&status),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn set_semantic_search(&self, enabled: bool) -> Outcome {
        match (self.semantic_search)(enabled).await {
            Ok(status) => semantic_ok(&status),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn get_semantic_search(&self) -> Outcome {
        match (self.get_semantic_search)().await {
            Ok(status) => semantic_ok(&status),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn search_memory(
        &self,
        project_id: ProjectId,
        query: String,
        kinds: Vec<SearchKind>,
        limit: Option<u32>,
    ) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            let kinds = kinds.into_iter().map(mapping::search_kind_in).collect();
            match self.memory.search_ui(id, query, kinds, limit).await {
                Ok(page) => Outcome::Success {
                    output: CommandOutput::MemorySearch {
                        results: mapping::memory_search(&page),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_memory_record(
        &self,
        project_id: ProjectId,
        record_id: MemoryRecordId,
    ) -> Outcome {
        self.with_record(project_id, record_id, |project, id| async move {
            self.record_view(project, id).await
        })
        .await
    }

    pub(super) async fn remember_memory_record(
        &self,
        project_id: ProjectId,
        kind: MemoryKind,
        title: String,
        body: String,
        tags: Vec<String>,
    ) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self
                .memory
                .remember(
                    id,
                    Sender::User,
                    NewRecord {
                        kind: mapping::memory_kind_in(kind),
                        title,
                        body,
                        tags,
                        links: Vec::new(),
                    },
                )
                .await
            {
                Ok(record) => self.record_view(id, record.id()).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn supersede_memory_record(
        &self,
        project_id: ProjectId,
        record_id: MemoryRecordId,
        body: String,
    ) -> Outcome {
        self.with_record(project_id, record_id, |project, id| async move {
            match self.memory.supersede(project, id, body, Sender::User).await {
                Ok(record) => self.record_view(project, record.id()).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn retire_memory_record(
        &self,
        project_id: ProjectId,
        record_id: MemoryRecordId,
    ) -> Outcome {
        self.with_record(project_id, record_id, |project, id| async move {
            match self.memory.retire(project, id).await {
                Ok(record) => self.record_view(project, record.id()).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn with_record<F, Fut>(
        &self,
        project_id: ProjectId,
        record_id: MemoryRecordId,
        f: F,
    ) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId, kas_domain::MemoryRecordId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        let record = match mapping::parse_memory_record_id(&record_id) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project_id, |project| f(project, record))
            .await
    }

    async fn record_view(
        &self,
        project: kas_domain::ProjectId,
        id: kas_domain::MemoryRecordId,
    ) -> Outcome {
        match self.memory.history(project, id).await {
            Ok(history) => {
                let Some(record) = history.first() else {
                    return failure(kas_app::AppError::NotFound {
                        entity: "memory record",
                        id: id.to_string(),
                    });
                };
                Outcome::Success {
                    output: CommandOutput::MemoryRecord {
                        record: mapping::memory_record_view(record, &history),
                    },
                }
            }
            Err(err) => failure(err),
        }
    }
}

fn semantic_ok(status: &kas_app::SemanticSearchStatus) -> Outcome {
    Outcome::Success {
        output: CommandOutput::SemanticSearch {
            status: mapping::semantic_search_status(status),
        },
    }
}

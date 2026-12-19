//! Memory status and semantic-search switch UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome, ProjectId};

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
            Ok((enabled, status)) => Outcome::Success {
                output: CommandOutput::SemanticSearch {
                    status: mapping::semantic_search_status(enabled, &status),
                },
            },
            Err(err) => failure(err),
        }
    }
}

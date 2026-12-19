//! Project storage report and cleanup UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_domain::Actor;
use kas_protocol::{CleanupRequest, CommandOutput, Outcome, ProjectId};

impl Handler {
    pub(super) async fn get_storage(&self, project_id: ProjectId) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.storage.report(id).await {
                Ok(report) => Outcome::Success {
                    output: CommandOutput::Storage {
                        report: mapping::storage_report(&report),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn cleanup_storage(
        &self,
        project_id: ProjectId,
        request: CleanupRequest,
        confirmed: bool,
    ) -> Outcome {
        let request = match mapping::cleanup_request_in(&request) {
            Ok(request) => request,
            Err(err) => return super::domain_failure(err),
        };
        self.with_project_id(project_id, |id| async move {
            match self
                .storage
                .cleanup(id, request, Actor::User, confirmed)
                .await
            {
                Ok(outcome) => Outcome::Success {
                    output: CommandOutput::Cleanup {
                        outcome: mapping::cleanup_outcome(&outcome),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}

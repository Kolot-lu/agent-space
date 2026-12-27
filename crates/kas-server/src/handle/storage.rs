//! Project storage report, cleanup, rescan and dismiss UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_domain::{Actor, ProjectId as DomainProjectId, StorageReport as AppReport};
use kas_protocol::{CleanupRequest, CommandOutput, Outcome, ProjectId};

#[derive(Clone, Copy)]
enum ReportView {
    Cached,
    Fresh,
}

impl Handler {
    pub(super) async fn get_storage(&self, project_id: ProjectId) -> Outcome {
        self.storage_view(project_id, ReportView::Cached).await
    }

    pub(super) async fn rescan_storage(&self, project_id: ProjectId) -> Outcome {
        self.storage_view(project_id, ReportView::Fresh).await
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

    pub(super) async fn dismiss_storage_request(
        &self,
        project_id: ProjectId,
        item_id: String,
    ) -> Outcome {
        let item = match mapping::storage_item_id_in(&item_id) {
            Ok(item) => item,
            Err(err) => return super::domain_failure(err),
        };
        self.with_project_id(project_id, |id| async move {
            match self.storage.dismiss_request(id, item).await {
                Ok(report) => self.storage_success(id, report).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn set_build_budget(&self, bytes: Option<u64>) -> Outcome {
        match self.storage.set_build_budget(bytes).await {
            Ok(()) => Outcome::Success {
                output: CommandOutput::Done,
            },
            Err(err) => failure(err),
        }
    }

    async fn storage_view(&self, project_id: ProjectId, view: ReportView) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            let result = match view {
                ReportView::Cached => self.storage.report(id).await,
                ReportView::Fresh => self.storage.rescan(id).await,
            };
            match result {
                Ok(report) => self.storage_success(id, report).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn storage_success(&self, project: DomainProjectId, report: AppReport) -> Outcome {
        let (level, free_percent, needed_bytes) = self.storage.disk_banner(project).await;
        let build_output = mapping::build_output(self.storage.build_output(project).await);
        Outcome::Success {
            output: CommandOutput::Storage {
                report: mapping::storage_report(
                    &report,
                    build_output,
                    mapping::storage_disk(level, free_percent, needed_bytes),
                    self.storage.last_auto_cleanup(project),
                ),
            },
        }
    }
}

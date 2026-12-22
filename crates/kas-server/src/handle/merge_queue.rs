//! Merge-queue UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{
    CommandOutput, MergeCheckDto, MergeEntryId, Outcome, ProjectId, RepoId, TaskId,
};

impl Handler {
    pub(super) async fn get_merge_queue(&self, project: ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            super::mapped(self.merge_queue.list(id).await, |entries| {
                CommandOutput::MergeQueue {
                    entries: entries.iter().map(mapping::merge_entry).collect(),
                }
            })
        })
        .await
    }

    pub(super) async fn cancel_merge(&self, task: TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(self.merge_queue.cancel_task(id).await, |_| {
                CommandOutput::Done
            })
        })
        .await
    }

    pub(super) async fn retry_merge(&self, entry: MergeEntryId) -> Outcome {
        let id = match mapping::parse_merge_entry_id(&entry) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        super::mapped(self.merge_queue.retry(id).await, |entry| {
            CommandOutput::MergeEntry {
                entry: mapping::merge_entry(&entry),
            }
        })
    }

    pub(super) async fn set_merge_checks(
        &self,
        project: ProjectId,
        repo: RepoId,
        checks: Vec<MergeCheckDto>,
    ) -> Outcome {
        self.with_project_id(project, |project_id| async move {
            let repo_id = match mapping::parse_repo_id(&repo) {
                Ok(id) => id,
                Err(error) => return Outcome::Failure { error },
            };
            let parsed = match parse_checks(&checks) {
                Ok(parsed) => parsed,
                Err(err) => return super::domain_failure(err),
            };
            match self
                .merge_queue
                .set_checks(project_id, repo_id, parsed)
                .await
            {
                Ok(updated) => match self.projects.get(project_id).await {
                    Ok(loaded) => Outcome::Success {
                        output: CommandOutput::Repo {
                            repo: mapping::project_repo(
                                &updated,
                                loaded.primary_repo().map(kas_domain::Repo::id),
                            ),
                        },
                    },
                    Err(err) => failure(err),
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}

fn parse_checks(
    checks: &[MergeCheckDto],
) -> Result<Vec<kas_domain::MergeCheck>, kas_domain::DomainError> {
    checks.iter().map(mapping::merge_check_in).collect()
}

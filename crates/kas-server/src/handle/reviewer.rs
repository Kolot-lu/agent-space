//! Reviewer policy and task-review UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, ModelChoice, Outcome, ProjectId, ReviewerPolicyDto, TaskId};

impl Handler {
    pub(super) async fn get_reviewer_policy(&self, project: ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.reviewer.get_policy(id).await {
                Ok(policy) => Outcome::Success {
                    output: CommandOutput::ReviewerPolicy {
                        policy: mapping::reviewer_policy(&policy),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn set_reviewer_policy(
        &self,
        project: ProjectId,
        enabled: bool,
        choice: Option<ModelChoice>,
    ) -> Outcome {
        let dto = ReviewerPolicyDto { enabled, choice };
        let policy = match mapping::reviewer_policy_in(&dto) {
            Ok(policy) => policy,
            Err(error) => return Outcome::Failure { error },
        };
        let reviewer = std::sync::Arc::clone(&self.reviewer);
        self.with_project_id(project, move |id| async move {
            if let Err(err) = reviewer.set_policy(id, policy).await {
                return failure(err);
            }
            Outcome::Success {
                output: CommandOutput::Done,
            }
        })
        .await
    }

    pub(super) async fn list_task_reviews(&self, project: ProjectId, task: TaskId) -> Outcome {
        self.with_project_id(project.clone(), |project_id| async move {
            let task_id = match mapping::parse_task_id(&task) {
                Ok(id) => id,
                Err(error) => return Outcome::Failure { error },
            };
            match self.reviewer.list_for_task(task_id).await {
                Ok(rows) => {
                    if rows.iter().any(|row| row.project() != project_id) {
                        return failure(kas_app::AppError::NotFound {
                            entity: "task",
                            id: task_id.to_string(),
                        });
                    }
                    Outcome::Success {
                        output: CommandOutput::TaskReviews {
                            reviews: rows.iter().map(mapping::task_review_record).collect(),
                        },
                    }
                }
                Err(err) => failure(err),
            }
        })
        .await
    }
}

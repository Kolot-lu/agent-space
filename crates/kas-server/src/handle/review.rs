//! Task review, approve-and-merge, and send-back UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_domain::TaskId;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn get_task_review(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            match self.review.get(id).await {
                Ok(review) => Outcome::Success {
                    output: CommandOutput::TaskReview {
                        review: mapping::task_review(&review),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn approve_task(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            match self.review.approve(id).await {
                Ok(outcome) => Outcome::Success {
                    output: CommandOutput::ApproveOutcome {
                        outcome: mapping::approve_outcome(&outcome),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn send_back_task(
        &self,
        task: kas_protocol::TaskId,
        comment: String,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            match self.review.send_back(id, comment).await {
                Ok(task) => Outcome::Success {
                    output: CommandOutput::Task {
                        task: mapping::task(&task),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn with_task<F, Fut>(&self, task: kas_protocol::TaskId, f: F) -> Outcome
    where
        F: FnOnce(TaskId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        match mapping::parse_task_id(&task) {
            Ok(id) => f(id).await,
            Err(error) => Outcome::Failure { error },
        }
    }
}

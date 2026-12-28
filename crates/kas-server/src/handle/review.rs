//! Task review, approve-and-merge, and send-back UI commands.

use super::Handler;
use crate::mapping;
use kas_app::ProjectScope;
use kas_domain::{Sender, TaskTitle};
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn get_task_review(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(self.review.get(ProjectScope::Owner, id).await, |review| {
                CommandOutput::TaskReview {
                    review: mapping::task_review(&review),
                }
            })
        })
        .await
    }

    pub(super) async fn approve_task(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.review.approve(ProjectScope::Owner, id).await,
                |outcome| CommandOutput::ApproveOutcome {
                    outcome: mapping::approve_outcome(&outcome),
                },
            )
        })
        .await
    }

    pub(super) async fn send_back_task(
        &self,
        task: kas_protocol::TaskId,
        comment: String,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.review
                    .send_back(ProjectScope::Owner, id, comment)
                    .await,
                |task| CommandOutput::Task {
                    task: mapping::task(&task),
                },
            )
        })
        .await
    }

    pub(super) async fn add_task_decision(
        &self,
        task: kas_protocol::TaskId,
        text: String,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.review
                    .add_decision(ProjectScope::Owner, id, &text, Sender::User)
                    .await,
                |task| CommandOutput::Task {
                    task: mapping::task(&task),
                },
            )
        })
        .await
    }

    pub(super) async fn remove_task_decision(
        &self,
        task: kas_protocol::TaskId,
        number: u32,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.review
                    .remove_decision(ProjectScope::Owner, id, number, Sender::User)
                    .await,
                |task| CommandOutput::Task {
                    task: mapping::task(&task),
                },
            )
        })
        .await
    }

    pub(super) async fn link_tasks(
        &self,
        task: kas_protocol::TaskId,
        other: kas_protocol::TaskId,
        kind: kas_protocol::TaskLinkKind,
        remove: bool,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            self.with_task(other, |other| async move {
                super::mapped(
                    self.review
                        .link_tasks(
                            ProjectScope::Owner,
                            id,
                            other,
                            mapping::task_link_kind(kind),
                            remove,
                        )
                        .await,
                    |task| CommandOutput::Task {
                        task: mapping::task(&task),
                    },
                )
            })
            .await
        })
        .await
    }

    pub(super) async fn edit_task(
        &self,
        task: kas_protocol::TaskId,
        title: Option<String>,
        description: Option<String>,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            let title = match title.map(TaskTitle::new).transpose() {
                Ok(title) => title,
                Err(err) => return super::domain_failure(err),
            };
            super::mapped(
                self.review
                    .edit_task(ProjectScope::Owner, id, title, description, Sender::User)
                    .await,
                |edited| CommandOutput::Task {
                    task: mapping::task(&edited.task),
                },
            )
        })
        .await
    }

    pub(super) async fn cancel_task(
        &self,
        task: kas_protocol::TaskId,
        reason: Option<String>,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.review
                    .cancel_task(ProjectScope::Owner, id, reason, Sender::User)
                    .await,
                |cancelled| CommandOutput::Task {
                    task: mapping::task(&cancelled.task),
                },
            )
        })
        .await
    }

    pub(super) async fn reopen_task(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.review.reopen_task(ProjectScope::Owner, id).await,
                |task| CommandOutput::Task {
                    task: mapping::task(&task),
                },
            )
        })
        .await
    }
}

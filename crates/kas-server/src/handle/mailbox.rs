//! Task list, mailbox messages, coordinator prompt and doctor commands.

use super::{Handler, capped_limit, done, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome, PermissionMode};

impl Handler {
    pub(super) async fn list_tasks(&self, project: kas_protocol::ProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.tasks.list(id).await {
                Ok(tasks) => Outcome::Success {
                    output: CommandOutput::Tasks {
                        tasks: tasks.iter().map(mapping::task).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn send_to_coordinator(
        &self,
        project: kas_protocol::ProjectId,
        text: String,
        permission_mode: Option<PermissionMode>,
    ) -> Outcome {
        let mode = permission_mode.map(mapping::permission_mode_in);
        self.with_project_id(project, |id| async move {
            match self.coordinator.send(id, text, mode).await {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn list_messages(
        &self,
        project: kas_protocol::ProjectId,
        limit: u32,
    ) -> Outcome {
        let capped = capped_limit(limit);
        self.with_project_id(project, |id| async move {
            match self.mailbox.list_by_project(id, capped).await {
                Ok(messages) => {
                    // Repo returns oldest-first among the newest N; protocol wants newest first.
                    let mut wire: Vec<_> = messages.iter().map(mapping::message).collect();
                    wire.reverse();
                    Outcome::Success {
                        output: CommandOutput::Messages { messages: wire },
                    }
                }
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn doctor(&self) -> Outcome {
        let report = (self.doctor)().await;
        Outcome::Success {
            output: CommandOutput::Doctor {
                report: mapping::doctor_report(&report),
            },
        }
    }
}

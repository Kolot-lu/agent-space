//! Checkpoint list / create / diff / rollback UI commands.

use super::Handler;
use crate::mapping;
use kas_app::ProjectScope;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn list_checkpoints(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.checkpoints.list(ProjectScope::Owner, id).await,
                |checkpoints| CommandOutput::TaskCheckpoints {
                    checkpoints: mapping::task_checkpoints(&checkpoints),
                },
            )
        })
        .await
    }

    pub(super) async fn create_checkpoint(
        &self,
        task: kas_protocol::TaskId,
        label: String,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.checkpoints
                    .create(ProjectScope::Owner, id, label)
                    .await,
                |checkpoint| CommandOutput::Checkpoint {
                    checkpoint: mapping::checkpoint(&checkpoint),
                },
            )
        })
        .await
    }

    pub(super) async fn checkpoint_diff(&self, task: kas_protocol::TaskId, number: u32) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.checkpoints.diff(ProjectScope::Owner, id, number).await,
                |files| CommandOutput::FileChanges {
                    files: mapping::file_changes(&files),
                },
            )
        })
        .await
    }

    pub(super) async fn rollback_checkpoint(
        &self,
        task: kas_protocol::TaskId,
        number: u32,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.checkpoints
                    .rollback(ProjectScope::Owner, id, number)
                    .await,
                |outcome| CommandOutput::RollbackOutcome {
                    outcome: mapping::rollback_outcome(&outcome),
                },
            )
        })
        .await
    }
}

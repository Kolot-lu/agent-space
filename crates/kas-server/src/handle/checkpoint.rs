//! Checkpoint list / create / diff / rollback UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn list_checkpoints(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            match self.checkpoints.list(id).await {
                Ok(checkpoints) => Outcome::Success {
                    output: CommandOutput::TaskCheckpoints {
                        checkpoints: mapping::task_checkpoints(&checkpoints),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn create_checkpoint(
        &self,
        task: kas_protocol::TaskId,
        label: String,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            match self.checkpoints.create(id, label).await {
                Ok(checkpoint) => Outcome::Success {
                    output: CommandOutput::Checkpoint {
                        checkpoint: mapping::checkpoint(&checkpoint),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn checkpoint_diff(&self, task: kas_protocol::TaskId, number: u32) -> Outcome {
        self.with_task(task, |id| async move {
            match self.checkpoints.diff(id, number).await {
                Ok(files) => Outcome::Success {
                    output: CommandOutput::FileChanges {
                        files: mapping::file_changes(&files),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn rollback_checkpoint(
        &self,
        task: kas_protocol::TaskId,
        number: u32,
    ) -> Outcome {
        self.with_task(task, |id| async move {
            match self.checkpoints.rollback(id, number).await {
                Ok(outcome) => Outcome::Success {
                    output: CommandOutput::RollbackOutcome {
                        outcome: mapping::rollback_outcome(&outcome),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}

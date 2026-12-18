//! Task worktree checkpoints: list, create, diff, rollback, prune.

mod auto;
mod service;

pub(crate) use auto::{
    LABEL_BEFORE_START, LABEL_SENT_BACK, LABEL_SUBMITTED, maybe_auto_checkpoint,
};
pub use service::{CheckpointService, CheckpointTarget, RollbackOutcome, TaskCheckpoints};

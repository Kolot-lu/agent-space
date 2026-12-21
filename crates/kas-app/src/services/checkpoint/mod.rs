//! Task worktree checkpoints: list, create, diff, rollback, prune.

mod auto;
mod multi;
mod service;
mod types;

pub(crate) use auto::{
    LABEL_BEFORE_START, LABEL_SENT_BACK, LABEL_SUBMITTED, maybe_auto_checkpoint,
};
pub use service::CheckpointService;
pub use types::{CheckpointTarget, RepoCheckpoints, RollbackOutcome, TaskCheckpoints};

//! Worktree checkpoints as hidden git commit refs (no stash, no real index writes).

mod create;
mod query;
mod refs;
mod restore;
mod tree;

pub(crate) use create::create_checkpoint;
pub(crate) use query::{checkpoint_diff, checkpoint_tasks, list_checkpoints};
pub(crate) use refs::delete_checkpoints;
pub(crate) use restore::restore_checkpoint;

//! Which worktrees the command queue is using.

use super::service::CommandService;
use crate::ports::WorktreeUse;
use std::path::{Path, PathBuf};

impl WorktreeUse for CommandService {
    fn while_no_command(&self, worktree: &Path, act: &mut dyn FnMut()) -> bool {
        let worktree = resolved(worktree);
        // Held while `act` runs: a new command cannot enter the queue meanwhile.
        let state = self.lock_state();
        let in_use = state
            .runs
            .values()
            .any(|run| !run.status().is_finished() && resolved(run.cwd()).starts_with(&worktree));
        if !in_use {
            act();
        }
        !in_use
    }
}

fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

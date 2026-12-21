//! Checkpoint DTOs.

use kas_app::{
    Checkpoint as AppCheckpoint, CheckpointList as AppList, CheckpointTarget as AppTarget,
    RepoCheckpoints as AppRepoCheckpoints, RollbackOutcome as AppRollback,
    TaskCheckpoints as AppTaskCheckpoints,
};
use kas_protocol::{
    Checkpoint, CheckpointList, CheckpointTarget, RepoCheckpoints, RepoId, RollbackOutcome,
    TaskCheckpoints, TaskId,
};

/// Maps application task checkpoints to the wire DTO.
#[must_use]
pub(crate) fn task_checkpoints(value: &AppTaskCheckpoints) -> TaskCheckpoints {
    TaskCheckpoints {
        task: TaskId::new(value.task.to_string()),
        agent: value
            .agent
            .map(|id| kas_protocol::AgentId::new(id.to_string())),
        target: checkpoint_target(&value.target),
    }
}

/// Maps a checkpoint to the wire DTO.
#[must_use]
pub(crate) fn checkpoint(value: &AppCheckpoint) -> Checkpoint {
    Checkpoint {
        number: value.number,
        label: value.label.clone(),
        created_at: value.created_at,
        commit: value.commit.clone(),
        head: value.head.clone(),
        files: value.files,
        added: value.added,
        removed: value.removed,
    }
}

/// Maps a rollback outcome to the wire DTO.
#[must_use]
pub(crate) fn rollback_outcome(value: &AppRollback) -> RollbackOutcome {
    RollbackOutcome {
        backup: checkpoint(&value.backup),
        paused_agent: value.paused_agent,
        untouched: value.untouched.clone(),
    }
}

fn checkpoint_target(target: &AppTarget) -> CheckpointTarget {
    match target {
        AppTarget::NoAssignee => CheckpointTarget::NoAssignee,
        AppTarget::InPlace => CheckpointTarget::InPlace,
        AppTarget::Worktrees { repos } => CheckpointTarget::Worktrees {
            repos: repos.iter().map(repo_checkpoints).collect(),
        },
    }
}

fn repo_checkpoints(value: &AppRepoCheckpoints) -> RepoCheckpoints {
    RepoCheckpoints {
        repo: RepoId::new(value.repo.to_string()),
        repo_name: value.repo_name.clone(),
        list: checkpoint_list(&value.list),
    }
}

fn checkpoint_list(list: &AppList) -> CheckpointList {
    CheckpointList {
        items: list.items.iter().map(checkpoint).collect(),
        current: list.current,
    }
}

//! Live worktree diffs as `(repo, path)` pairs from every assignee checkout.
//!
//! Only what the task itself changed counts. A worker is often started from a branch that
//! already holds the work of other tasks (the coordinator's batch), so a diff against the
//! default branch alone would list all of it as the task's own.

use crate::services::agent_worktree::{
    CheckoutResolution, ResolvedWorktree, resolve_agent_checkouts,
};
use crate::{AppResult, Deps};
use kas_domain::{AgentKind, AgentWorkspace, ProjectId, RepoId, Task, TaskStatus};
use std::collections::{BTreeSet, HashMap};

/// Changed paths of the assignee across every checkout, tagged with that checkout's repo.
///
/// `Ok(None)` means skip the task (git failure on any checkout, or resolve failure).
/// No assignee or in-place agents yield an empty list.
pub(super) async fn assignee_live_paths(
    deps: &Deps,
    task: &Task,
) -> AppResult<Option<Vec<(RepoId, String)>>> {
    let resolution = match resolve_agent_checkouts(deps, task).await {
        Ok(resolution) => resolution,
        Err(err) => {
            tracing::warn!(
                task = %task.id(),
                %err,
                "overlap check skipped task; worktree resolve failed"
            );
            return Ok(None);
        }
    };
    let checkouts = match resolution {
        CheckoutResolution::NoAssignee | CheckoutResolution::InPlace { .. } => {
            return Ok(Some(Vec::new()));
        }
        CheckoutResolution::Worktrees { checkouts, .. } => checkouts,
    };
    let batch = coordinator_heads(deps, task.project_id()).await;
    if task.status() == &TaskStatus::Review && in_the_batch(deps, task, &checkouts, &batch).await {
        // Its work is already in the coordinator's branch: nothing left to clash with.
        return Ok(None);
    }
    let mut paths = Vec::new();
    for resolved in checkouts {
        match own_paths(deps, &resolved, batch.get(&resolved.repo_id)).await {
            Ok(own) => paths.extend(own.into_iter().map(|path| (resolved.repo_id, path))),
            Err(err) => {
                tracing::warn!(
                    task = %task.id(),
                    %err,
                    "overlap check skipped task after git failure"
                );
                return Ok(None);
            }
        }
    }
    Ok(Some(paths))
}

/// The commit the project's coordinator stands on, per repository.
async fn coordinator_heads(deps: &Deps, project: ProjectId) -> HashMap<RepoId, String> {
    let mut heads = HashMap::new();
    let Ok(agents) = deps.agents.list_by_project(project).await else {
        return heads;
    };
    let Some(coordinator) = agents
        .into_iter()
        .find(|agent| agent.kind() == AgentKind::Coordinator)
    else {
        return heads;
    };
    let Some(workspace @ AgentWorkspace::Worktree { .. }) = coordinator.workspace() else {
        return heads;
    };
    for checkout in workspace.checkouts() {
        if let Ok(Some(commit)) = deps.workspace.head_commit(&checkout.path).await {
            heads.insert(checkout.repo, commit);
        }
    }
    heads
}

/// Paths changed by the commits of `resolved` that neither the default branch nor the
/// coordinator's branch holds, plus its uncommitted files.
async fn own_paths(
    deps: &Deps,
    resolved: &ResolvedWorktree,
    batch: Option<&String>,
) -> AppResult<Vec<String>> {
    let mut own: Option<BTreeSet<String>> = None;
    for base in std::iter::once(&resolved.default_branch).chain(batch) {
        let changed = deps
            .workspace
            .changed_paths(&resolved.worktree, base)
            .await?;
        own = Some(match own {
            None => changed.into_iter().collect(),
            Some(known) => changed
                .into_iter()
                .filter(|path| known.contains(path))
                .collect(),
        });
    }
    Ok(own.unwrap_or_default().into_iter().collect())
}

/// Whether every hand-in of `task` is already held by the coordinator's branch.
async fn in_the_batch(
    deps: &Deps,
    task: &Task,
    checkouts: &[ResolvedWorktree],
    batch: &HashMap<RepoId, String>,
) -> bool {
    if task.hand_ins().is_empty() {
        return false;
    }
    for point in task.hand_ins() {
        let (Some(checkout), Some(head)) = (
            checkouts.iter().find(|item| item.repo_id == point.repo),
            batch.get(&point.repo),
        ) else {
            return false;
        };
        let work = deps
            .workspace
            .held_work(&checkout.repo, None, &point.commit, head)
            .await;
        if !matches!(work, Ok(Some(_))) {
            return false;
        }
    }
    true
}

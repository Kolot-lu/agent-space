//! Live worktree diffs as `(repo, path)` pairs from every assignee checkout.

use crate::services::agent_worktree::{CheckoutResolution, resolve_agent_checkouts};
use crate::{AppResult, Deps};
use kas_domain::{RepoId, Task};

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
    let mut paths = Vec::new();
    for resolved in checkouts {
        match deps
            .workspace
            .changed_paths(&resolved.worktree, &resolved.default_branch)
            .await
        {
            Ok(live) => paths.extend(live.into_iter().map(|path| (resolved.repo_id, path))),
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

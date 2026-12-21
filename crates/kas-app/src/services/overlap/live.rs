//! Live worktree diffs as `(repo, path)` pairs from every assignee checkout.

use crate::services::lookup::{load_project, not_found};
use crate::{AppResult, Deps};
use kas_domain::{AgentWorkspace, RepoId, Task};

/// Changed paths of the assignee across every checkout, tagged with that checkout's repo.
///
/// `Ok(None)` means skip the task (git failure on any checkout, or resolve failure).
/// No assignee or in-place agents yield an empty list.
pub(super) async fn assignee_live_paths(
    deps: &Deps,
    task: &Task,
) -> AppResult<Option<Vec<(RepoId, String)>>> {
    let Some(agent_id) = task.assignee() else {
        return Ok(Some(Vec::new()));
    };
    let agent = match not_found(
        "agent",
        agent_id.to_string(),
        deps.agents.get(agent_id).await?,
    ) {
        Ok(agent) => agent,
        Err(err) => {
            tracing::warn!(task = %task.id(), %err, "overlap check skipped task; agent missing");
            return Ok(None);
        }
    };
    let Some(workspace) = agent.workspace() else {
        return Ok(Some(Vec::new()));
    };
    if matches!(workspace, AgentWorkspace::InPlace { .. }) {
        return Ok(Some(Vec::new()));
    }
    let project = match load_project(deps, task.project_id()).await {
        Ok(project) => project,
        Err(err) => {
            tracing::warn!(
                task = %task.id(),
                %err,
                "overlap check skipped task; worktree resolve failed"
            );
            return Ok(None);
        }
    };
    let mut paths = Vec::new();
    for checkout in workspace.checkouts() {
        let Some(repo) = project
            .repos()
            .iter()
            .find(|item| item.id() == checkout.repo)
        else {
            tracing::warn!(
                task = %task.id(),
                repo = %checkout.repo,
                "overlap check skipped task; checkout repo missing"
            );
            return Ok(None);
        };
        match deps
            .workspace
            .changed_paths(&checkout.path, repo.default_branch())
            .await
        {
            Ok(live) => paths.extend(live.into_iter().map(|path| (checkout.repo, path))),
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

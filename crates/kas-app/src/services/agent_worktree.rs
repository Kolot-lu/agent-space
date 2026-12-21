//! Shared task → assignee → worktree resolution for review and checkpoints.

use super::lookup::not_found;
use crate::{AppError, AppResult, Deps};
use kas_domain::{AgentId, AgentWorkspace, RepoId, Task};
use std::path::PathBuf;

/// Resolved agent worktree paths for a task assignee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedWorktree {
    /// Assignee agent id.
    pub agent_id: AgentId,
    /// Agent worktree cwd.
    pub worktree: PathBuf,
    /// Repository checkout path (shared refs).
    pub repo: PathBuf,
    /// Repository id.
    pub repo_id: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Default branch (merge target).
    pub default_branch: String,
}

/// Classification of where a task's agent works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WorktreeResolution {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder.
    InPlace {
        /// Assignee agent id.
        agent_id: AgentId,
    },
    /// Assignee has its own worktree of one project repo.
    Worktree(ResolvedWorktree),
}

/// Resolves the assignee workspace for `task`.
pub(crate) async fn resolve_agent_worktree(
    deps: &Deps,
    task: &Task,
) -> AppResult<WorktreeResolution> {
    let Some(agent_id) = task.assignee() else {
        return Ok(WorktreeResolution::NoAssignee);
    };
    let agent = not_found(
        "agent",
        agent_id.to_string(),
        deps.agents.get(agent_id).await?,
    )?;
    match agent.workspace() {
        None | Some(AgentWorkspace::InPlace { .. }) => Ok(WorktreeResolution::InPlace { agent_id }),
        Some(AgentWorkspace::Worktree { cwd, repo, .. }) => {
            let meta = repo_meta(deps, task.project_id(), *repo).await?;
            Ok(WorktreeResolution::Worktree(ResolvedWorktree {
                agent_id,
                worktree: cwd.clone(),
                repo: meta.path,
                repo_id: *repo,
                repo_name: meta.name,
                default_branch: meta.default_branch,
            }))
        }
    }
}

struct RepoMeta {
    name: String,
    path: PathBuf,
    default_branch: String,
}

async fn repo_meta(
    deps: &Deps,
    project_id: kas_domain::ProjectId,
    repo: RepoId,
) -> AppResult<RepoMeta> {
    let project = not_found(
        "project",
        project_id.to_string(),
        deps.projects.get(project_id).await?,
    )?;
    let repo_entity = project
        .repos()
        .iter()
        .find(|item| item.id() == repo)
        .ok_or_else(|| AppError::NotFound {
            entity: "repo",
            id: repo.to_string(),
        })?;
    Ok(RepoMeta {
        name: repo_entity.name().as_str().to_owned(),
        path: repo_entity.path().to_path_buf(),
        default_branch: repo_entity.default_branch().to_owned(),
    })
}

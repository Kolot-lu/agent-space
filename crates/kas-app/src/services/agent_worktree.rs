//! Shared task → assignee → worktree resolution for review, checkpoints, overlap and rules.

use super::lookup::not_found;
use crate::{AppError, AppResult, Deps};
use kas_domain::{AgentId, AgentWorkspace, RepoId, Task};
use std::path::PathBuf;

/// Resolved agent worktree paths for one checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedWorktree {
    /// Assignee agent id.
    pub agent_id: AgentId,
    /// Agent worktree cwd for this checkout.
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

/// Classification of where a task's agent works (primary checkout only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WorktreeResolution {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder.
    InPlace {
        /// Assignee agent id.
        agent_id: AgentId,
    },
    /// Assignee has its own worktree of the primary (cwd) project repo.
    Worktree(ResolvedWorktree),
}

/// Every worktree checkout of the assignee (primary first), when present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CheckoutResolution {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder.
    InPlace {
        /// Assignee agent id.
        agent_id: AgentId,
    },
    /// One or more worktree checkouts (cwd first).
    Worktrees {
        /// Assignee agent id.
        agent_id: AgentId,
        /// Every checkout, primary first.
        checkouts: Vec<ResolvedWorktree>,
    },
}

/// Resolves the assignee's primary workspace for `task`.
pub(crate) async fn resolve_agent_worktree(
    deps: &Deps,
    task: &Task,
) -> AppResult<WorktreeResolution> {
    match resolve_agent_checkouts(deps, task).await? {
        CheckoutResolution::NoAssignee => Ok(WorktreeResolution::NoAssignee),
        CheckoutResolution::InPlace { agent_id } => Ok(WorktreeResolution::InPlace { agent_id }),
        CheckoutResolution::Worktrees { checkouts, .. } => {
            let primary = checkouts
                .into_iter()
                .next()
                .ok_or_else(|| AppError::Validation("assignee has no worktree".into()))?;
            Ok(WorktreeResolution::Worktree(primary))
        }
    }
}

/// Resolves every checkout of the assignee for `task`.
pub(crate) async fn resolve_agent_checkouts(
    deps: &Deps,
    task: &Task,
) -> AppResult<CheckoutResolution> {
    let Some(agent_id) = task.assignee() else {
        return Ok(CheckoutResolution::NoAssignee);
    };
    let agent = not_found(
        "agent",
        agent_id.to_string(),
        deps.agents.get(agent_id).await?,
    )?;
    match agent.workspace() {
        None | Some(AgentWorkspace::InPlace { .. } | AgentWorkspace::ReadOnly { .. }) => {
            Ok(CheckoutResolution::InPlace { agent_id })
        }
        Some(workspace @ AgentWorkspace::Worktree { .. }) => {
            let checkouts = workspace.checkouts();
            let mut resolved = Vec::with_capacity(checkouts.len());
            for checkout in checkouts {
                let meta = repo_meta(deps, task.project_id(), checkout.repo).await?;
                resolved.push(ResolvedWorktree {
                    agent_id,
                    worktree: checkout.path,
                    repo: meta.path,
                    repo_id: checkout.repo,
                    repo_name: meta.name,
                    default_branch: meta.default_branch,
                });
            }
            Ok(CheckoutResolution::Worktrees {
                agent_id,
                checkouts: resolved,
            })
        }
    }
}

/// Returns every checkout or a validation error when the assignee has none.
pub(crate) async fn require_checkouts(
    deps: &Deps,
    task: &Task,
    message: &str,
) -> AppResult<Vec<ResolvedWorktree>> {
    match resolve_agent_checkouts(deps, task).await? {
        CheckoutResolution::Worktrees { checkouts, .. } if !checkouts.is_empty() => Ok(checkouts),
        _ => Err(AppError::Validation(message.into())),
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

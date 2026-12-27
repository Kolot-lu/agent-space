//! Repo selection and workspace updates for checkout request, release and sync.

use crate::{AppError, AppResult};
use kas_domain::{Agent, AgentWorkspace, Project, Repo, RepoAccess, RepoCheckout, RepoId};
use std::path::{Path, PathBuf};

use super::workspace_ops::ReleasedCheckout;

pub(super) fn resolve_agent_repo<'a>(
    project: &'a Project,
    agent: &Agent,
    repo: Option<RepoId>,
) -> AppResult<&'a Repo> {
    let role = agent.role();
    let held = match agent.workspace() {
        Some(AgentWorkspace::Worktree { repo, .. }) => Some(*repo),
        _ => None,
    };
    match repo.or_else(|| project.agent_primary_repo(role).map(Repo::id).or(held)) {
        Some(id) => resolve_repo(project, Some(id)),
        None if project.repos().is_empty() => Err(AppError::Validation(
            "project has no repository for a workspace".into(),
        )),
        None => Err(AppError::Validation(format!(
            "role {role} may not write to any repository: set Write for it under Project \
             settings → Repositories"
        ))),
    }
}

/// Refuses a new writable checkout of a repo the settings set to Read or None for this role.
/// A repo nobody chose anything for may still be requested.
pub(super) fn require_write(agent: &Agent, repo: &Repo) -> AppResult<()> {
    let role = agent.role();
    if matches!(repo.chosen_access(role), None | Some(RepoAccess::Write)) {
        return Ok(());
    }
    Err(AppError::Validation(format!(
        "role {role} may not write to {}: set Write for it under Project settings → \
         Repositories",
        repo.name()
    )))
}

pub(super) fn resolve_repo(project: &Project, repo: Option<RepoId>) -> AppResult<&Repo> {
    match repo {
        Some(id) => project
            .repos()
            .iter()
            .find(|item| item.id() == id)
            .ok_or_else(|| AppError::NotFound {
                entity: "repo",
                id: id.to_string(),
            }),
        None => project.primary_repo().ok_or_else(|| {
            AppError::Validation("project has no repository for a workspace".into())
        }),
    }
}

pub(super) fn attach_checkout(
    workspace: Option<&AgentWorkspace>,
    repo: RepoId,
    path: PathBuf,
) -> AgentWorkspace {
    match workspace {
        Some(AgentWorkspace::Worktree {
            cwd,
            repo: held,
            others,
            read_only,
        }) => {
            let mut others = others.clone();
            others.push(RepoCheckout { repo, path });
            AgentWorkspace::Worktree {
                cwd: cwd.clone(),
                repo: *held,
                others,
                read_only: read_only.clone(),
            }
        }
        other => AgentWorkspace::Worktree {
            cwd: path,
            repo,
            others: Vec::new(),
            read_only: other
                .map_or(&[][..], AgentWorkspace::read_only_checkouts)
                .iter()
                .filter(|snapshot| snapshot.repo != repo)
                .cloned()
                .collect(),
        },
    }
}

pub(super) fn workspace_after_release(
    workspace: &AgentWorkspace,
    repo: Option<RepoId>,
    root: &Path,
) -> AgentWorkspace {
    let remaining = remaining_after_release(workspace, repo);
    match remaining.split_first() {
        None => AgentWorkspace::InPlace {
            cwd: root.to_path_buf(),
        },
        Some((first, rest)) => AgentWorkspace::Worktree {
            cwd: first.path.clone(),
            repo: first.repo,
            others: rest.to_vec(),
            read_only: workspace.read_only_checkouts().to_vec(),
        },
    }
}

fn remaining_after_release(workspace: &AgentWorkspace, repo: Option<RepoId>) -> Vec<RepoCheckout> {
    let Some(repo) = repo else {
        return Vec::new();
    };
    workspace
        .checkouts()
        .into_iter()
        .filter(|checkout| checkout.repo != repo)
        .collect()
}

pub(super) fn released_checkouts(
    project: &Project,
    workspace: &AgentWorkspace,
    repo: Option<RepoId>,
) -> AppResult<Vec<ReleasedCheckout>> {
    let selected = selected_checkouts(workspace, repo)?;
    Ok(selected
        .into_iter()
        .map(|checkout| ReleasedCheckout {
            repo: checkout.repo,
            name: repo_name(project, checkout.repo),
            path: checkout.path,
        })
        .collect())
}

pub(super) fn sync_targets(
    workspace: &AgentWorkspace,
    repo: Option<RepoId>,
) -> AppResult<Vec<RepoCheckout>> {
    selected_checkouts(workspace, repo)
}

fn selected_checkouts(
    workspace: &AgentWorkspace,
    repo: Option<RepoId>,
) -> AppResult<Vec<RepoCheckout>> {
    match repo {
        None => Ok(workspace.checkouts()),
        Some(id) => {
            let path = workspace
                .checkout_of(id)
                .ok_or_else(|| AppError::NotFound {
                    entity: "repo",
                    id: id.to_string(),
                })?;
            Ok(vec![RepoCheckout {
                repo: id,
                path: path.to_path_buf(),
            }])
        }
    }
}

fn repo_name(project: &Project, repo: RepoId) -> String {
    for item in project.repos() {
        if item.id() == repo {
            return item.name().as_str().to_owned();
        }
    }
    repo.to_string()
}

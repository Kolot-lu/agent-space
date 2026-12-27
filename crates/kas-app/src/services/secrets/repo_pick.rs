//! Which repo a secret lookup uses: the requested one, else the repo the command runs in.

use crate::AppResult;
use kas_domain::{Agent, AgentWorkspace, Project, RepoId};
use std::path::Path;

/// Repo for the lookup. `None` keeps the project-wide rule (project key, or the only repo key).
///
/// Without `requested`, the command's `cwd` (or the agent's own working folder) picks the
/// deepest project repo or agent checkout that contains it, so a nested repo wins over its
/// parent. A folder outside every repo falls back to the agent's worktree repo, as before.
///
/// # Errors
/// [`crate::AppError::NotFound`] when `requested` is not a repo of the project.
pub(super) fn resolve_repo(
    project: &Project,
    requested: Option<RepoId>,
    agent: Option<&Agent>,
    cwd: Option<&Path>,
) -> AppResult<Option<RepoId>> {
    if let Some(repo) = requested {
        super::checks::require_repo(project, repo)?;
        return Ok(Some(repo));
    }
    let workspace = agent.and_then(Agent::workspace);
    let folder = cwd.or_else(|| workspace.map(AgentWorkspace::cwd));
    if let Some(repo) = folder.and_then(|path| repo_containing(project, workspace, path)) {
        return Ok(Some(repo));
    }
    Ok(workspace.and_then(|item| match item {
        AgentWorkspace::Worktree { repo, .. } => Some(*repo),
        AgentWorkspace::ReadOnly { read_only, .. } => read_only.first().map(|item| item.repo),
        AgentWorkspace::InPlace { .. } => None,
    }))
}

/// The project repo or agent checkout with the deepest root that contains `path`.
fn repo_containing(
    project: &Project,
    workspace: Option<&AgentWorkspace>,
    path: &Path,
) -> Option<RepoId> {
    let repos = project
        .repos()
        .iter()
        .map(|repo| (repo.id(), repo.path().to_path_buf()));
    let checkouts = workspace
        .map_or_default(|item| {
            let mut all = item.checkouts();
            all.extend(item.read_only_checkouts().iter().cloned());
            all
        })
        .into_iter()
        .map(|checkout| (checkout.repo, checkout.path));
    repos
        .chain(checkouts)
        .filter(|(_, root)| path.starts_with(root))
        .max_by_key(|(_, root)| root.components().count())
        .map(|(repo, _)| repo)
}

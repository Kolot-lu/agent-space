//! Working-directory resolution and validation for command runs.

use crate::{AppError, AppResult};
use kas_domain::{Agent, AgentId, Project};
use std::path::{Component, Path, PathBuf};

/// Resolves `cwd` to an absolute path inside the project root or the agent's workspace.
///
/// # Errors
/// Returns [`AppError::Validation`] when the path is relative, escapes both roots, or the
/// project/agent records needed for the default are missing.
pub(super) fn resolve_cwd(
    project: &Project,
    agent: Option<&Agent>,
    cwd: Option<PathBuf>,
) -> AppResult<PathBuf> {
    let project_root = project.root();
    let workspace = agent.and_then(|a| a.workspace().map(|ws| ws.cwd().to_path_buf()));
    let resolved = if let Some(path) = cwd {
        path
    } else if let Some(ws) = workspace.clone() {
        ws
    } else if project_root.as_os_str().is_empty() {
        return Err(AppError::Validation(
            "project has no root path to use as cwd".to_owned(),
        ));
    } else {
        project_root.to_path_buf()
    };
    if !resolved.is_absolute() {
        return Err(AppError::Validation(
            "cwd must be an absolute path".to_owned(),
        ));
    }
    if has_dot_components(&resolved) {
        return Err(AppError::Validation(
            "cwd must not contain '.' or '..' components".to_owned(),
        ));
    }
    let under_project = !project_root.as_os_str().is_empty() && is_under(&resolved, project_root);
    let under_workspace = workspace.as_ref().is_some_and(|ws| is_under(&resolved, ws));
    if under_project || under_workspace {
        return Ok(resolved);
    }
    Err(AppError::Validation(
        "cwd must be inside the project root or the agent's workspace".to_owned(),
    ))
}

/// Loads the agent when `id` is `Some`, mapping missing rows to [`AppError::NotFound`].
pub(super) async fn load_agent_opt(
    agents: &dyn crate::ports::AgentRepo,
    id: Option<AgentId>,
) -> AppResult<Option<Agent>> {
    let Some(id) = id else {
        return Ok(None);
    };
    agents
        .get(id)
        .await?
        .ok_or(AppError::NotFound {
            entity: "agent",
            id: id.to_string(),
        })
        .map(Some)
}

fn is_under(path: &Path, root: &Path) -> bool {
    path.starts_with(root)
}

fn has_dot_components(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
}

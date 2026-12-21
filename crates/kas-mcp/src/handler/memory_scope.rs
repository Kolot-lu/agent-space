//! Repo and path arguments for memory MCP tools.

use kas_domain::{Project, RepoId, parse_repo_path};
use std::str::FromStr;

/// Resolves `repo` as a repository name or id.
pub(crate) fn resolve_repo(project: &Project, raw: &str) -> Result<RepoId, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("unknown repo".into());
    }
    if let Ok(id) = RepoId::from_str(text)
        && project.repos().iter().any(|repo| repo.id() == id)
    {
        return Ok(id);
    }
    project
        .repo_by_name(text)
        .map(kas_domain::Repo::id)
        .ok_or_else(|| format!("unknown repo: {text}"))
}

/// Combines an optional `repo` argument with a path that may be `name:path`.
pub(crate) fn scope_path(
    project: &Project,
    repo: Option<&str>,
    path: Option<&str>,
) -> Result<(Option<RepoId>, Option<String>), String> {
    let named = repo.map(|value| resolve_repo(project, value)).transpose()?;
    let Some(path) = path.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok((named, None));
    };
    if let Some((prefix, _)) = path.split_once(':')
        && project.repo_by_name(prefix).is_some()
    {
        let parsed = parse_repo_path(project, path).map_err(|err| err.to_string())?;
        if named.is_some_and(|id| id != parsed.repo) {
            return Err("path repo does not match repo".into());
        }
        let folder = (!parsed.path.is_empty()).then_some(parsed.path);
        return Ok((Some(parsed.repo), folder));
    }
    Ok((named, Some(path.to_owned())))
}

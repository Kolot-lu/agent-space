//! Resolve and validate plan-node paths against the project repos.

use crate::{AppError, AppResult};
use kas_domain::{NodeInput, PlanPath, Project, parse_repo_path, repo_prefix};

pub(super) fn resolve_node_paths(project: &Project, input: &mut NodeInput) -> AppResult<()> {
    let fallback = input
        .repo
        .or_else(|| project.primary_repo().map(kas_domain::Repo::id));
    let mut resolved = Vec::with_capacity(input.paths.len());
    for item in &input.paths {
        resolved.push(resolve_one(project, item, fallback)?);
    }
    input.paths = resolved;
    Ok(())
}

fn resolve_one(
    project: &Project,
    item: &PlanPath,
    fallback: Option<kas_domain::RepoId>,
) -> AppResult<PlanPath> {
    let (repo, path) = if repo_prefix(project, &item.path).is_some() {
        let parsed = parse_repo_path(project, &item.path).map_err(AppError::from)?;
        (Some(parsed.repo), parsed.path)
    } else {
        (item.repo.or(fallback), item.path.clone())
    };
    if let Some(id) = repo
        && !project.repos().iter().any(|seen| seen.id() == id)
    {
        return Err(AppError::Validation(format!(
            "path repo `{id}` is not in this project"
        )));
    }
    Ok(PlanPath { repo, path })
}

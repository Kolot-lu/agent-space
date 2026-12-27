//! Apply and undo repository role and primary-repo changeset kinds.

use super::normalize::find_repo;
use crate::services::ProjectService;
use crate::services::lookup::{load_project, not_found};
use crate::{AppError, AppResult, Deps};
use kas_domain::{ChangeKind, ProjectId, RepoAccess, RepoId, RoleName, UndoData};

pub(super) async fn apply_repo(
    deps: &Deps,
    project: ProjectId,
    kind: &ChangeKind,
) -> AppResult<Option<UndoData>> {
    match kind {
        ChangeKind::SetRepoRoles {
            repo, from, roles, ..
        } => apply_roles(deps, project, *repo, from, roles).await,
        ChangeKind::SetRepoAccess {
            repo,
            role,
            from,
            access,
            reset,
            ..
        } => {
            let change = AccessChange {
                from: *from,
                access: *access,
                reset: *reset,
            };
            apply_access(deps, project, *repo, role, change).await
        }
        ChangeKind::SetPrimaryRepo { repo, from, .. } => {
            apply_primary(deps, project, *repo, *from).await
        }
        _ => Err(AppError::Validation("expected a repository item".into())),
    }
}

pub(super) async fn undo_repo(deps: &Deps, project: ProjectId, undo: &UndoData) -> AppResult<bool> {
    let projects = ProjectService::new(deps.clone());
    match undo {
        UndoData::RepoRoles { repo, previous } => {
            projects
                .set_repo_roles(project, *repo, previous.clone())
                .await?;
            Ok(true)
        }
        UndoData::RepoAccess {
            repo,
            role,
            previous,
            was_default,
        } => {
            if was_default.unwrap_or(*previous == RepoAccess::None) {
                projects.reset_repo_access(project, *repo, role).await?;
            } else {
                projects
                    .set_repo_access(project, *repo, role, *previous)
                    .await?;
            }
            Ok(true)
        }
        UndoData::PrimaryRepo {
            previous: Some(repo),
        } => {
            projects.set_primary_repo(project, *repo).await?;
            Ok(true)
        }
        UndoData::PrimaryRepo { previous: None } => Ok(true),
        _ => Ok(false),
    }
}

async fn apply_roles(
    deps: &Deps,
    project: ProjectId,
    repo: RepoId,
    from: &[RoleName],
    roles: &[RoleName],
) -> AppResult<Option<UndoData>> {
    let loaded = load_project(deps, project).await?;
    let current = find_repo(&loaded, repo)?;
    if current.roles() != from {
        return Err(AppError::Validation(
            "stored repo roles no longer match `from`".into(),
        ));
    }
    let previous = current.roles().to_vec();
    ProjectService::new(deps.clone())
        .set_repo_roles(project, repo, roles.to_vec())
        .await?;
    Ok(Some(UndoData::RepoRoles { repo, previous }))
}

#[derive(Clone, Copy)]
struct AccessChange {
    from: RepoAccess,
    access: RepoAccess,
    reset: bool,
}

async fn apply_access(
    deps: &Deps,
    project: ProjectId,
    repo: RepoId,
    role: &RoleName,
    change: AccessChange,
) -> AppResult<Option<UndoData>> {
    let AccessChange {
        from,
        access,
        reset,
    } = change;
    let loaded = load_project(deps, project).await?;
    let found = find_repo(&loaded, repo)?;
    let previous = loaded.access_for(found, role);
    let was_default = found.chosen_access(role).is_none();
    // Items proposed before effective access was stored carry `None` for "not listed".
    let unchosen = was_default && from == RepoAccess::None;
    if previous != from && !unchosen {
        return Err(AppError::Validation(
            "stored repo access no longer matches `from`".into(),
        ));
    }
    let projects = ProjectService::new(deps.clone());
    if reset {
        // The default moves with the other repos; apply only the one that was approved.
        if loaded.default_access(found, role) != access {
            return Err(AppError::Validation(
                "the default repo access changed since this was proposed".into(),
            ));
        }
        projects.reset_repo_access(project, repo, role).await?;
    } else {
        projects
            .set_repo_access(project, repo, role, access)
            .await?;
    }
    Ok(Some(UndoData::RepoAccess {
        repo,
        role: role.clone(),
        previous,
        was_default: Some(was_default),
    }))
}

async fn apply_primary(
    deps: &Deps,
    project: ProjectId,
    repo: RepoId,
    from: Option<RepoId>,
) -> AppResult<Option<UndoData>> {
    let loaded = load_project(deps, project).await?;
    not_found(
        "repo",
        repo.to_string(),
        loaded
            .repos()
            .iter()
            .any(|item| item.id() == repo)
            .then_some(()),
    )?;
    let current = loaded.primary_repo().map(kas_domain::Repo::id);
    if current != from {
        return Err(AppError::Validation(
            "stored primary repo no longer matches `from`".into(),
        ));
    }
    ProjectService::new(deps.clone())
        .set_primary_repo(project, repo)
        .await?;
    Ok(Some(UndoData::PrimaryRepo { previous: current }))
}

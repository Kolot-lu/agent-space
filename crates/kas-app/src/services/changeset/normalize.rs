//! Fill changeset fields that the proposer may omit, before classification.

use super::ChangesetTargets;
use crate::services::attachment::load_attachment;
use crate::services::lookup::load_project;
use crate::{AppResult, Deps, ProjectScope};
use kas_domain::{ChangeAuthor, ChangeKind, Project, ProjectId, RepoAccess, RepoId, RoleName};

/// Fills `SetMcpServerRoles.from` from the stored server. User `AddMcpServer`
/// values that look secret move into the vault. Other authors may name vault
/// ids only; secret-looking plain values fail the propose.
pub(super) async fn normalize_kinds(
    deps: &Deps,
    targets: &ChangesetTargets,
    project: ProjectId,
    author: &ChangeAuthor,
    kinds: Vec<ChangeKind>,
) -> AppResult<Vec<ChangeKind>> {
    let mut out = Vec::with_capacity(kinds.len());
    for kind in kinds {
        refuse_removed_or_valued(&kind)?;
        out.push(normalize_one(deps, targets, project, author, kind).await?);
    }
    Ok(out)
}

async fn normalize_one(
    deps: &Deps,
    targets: &ChangesetTargets,
    project: ProjectId,
    author: &ChangeAuthor,
    kind: ChangeKind,
) -> AppResult<ChangeKind> {
    match kind {
        ChangeKind::SetMcpServerRoles { name, roles, .. } => {
            let from = targets.tooling.stored_roles(project, &name).await?;
            Ok(ChangeKind::SetMcpServerRoles { name, from, roles })
        }
        ChangeKind::SetSkillRoles { name, roles, .. } => {
            let from = targets.tooling.stored_skill_roles(project, &name).await?;
            Ok(ChangeKind::SetSkillRoles { name, from, roles })
        }
        ChangeKind::SetSecretRoles { secret, roles, .. } => {
            let meta =
                targets
                    .secrets
                    .secret_meta(secret)
                    .await?
                    .ok_or(crate::AppError::NotFound {
                        entity: "secret",
                        id: secret.to_string(),
                    })?;
            if meta.project() != project {
                return Err(crate::AppError::NotFound {
                    entity: "secret",
                    id: secret.to_string(),
                });
            }
            Ok(ChangeKind::SetSecretRoles {
                secret,
                name: meta.name().clone(),
                from: meta.roles().clone(),
                roles,
            })
        }
        ChangeKind::AddMcpServer { input } => {
            let input = if matches!(author, ChangeAuthor::User) {
                targets.tooling.sanitize_input(project, input).await?
            } else {
                crate::ToolingService::reject_proposal_secrets(&input)?;
                input
            };
            Ok(ChangeKind::AddMcpServer { input })
        }
        ChangeKind::SetRepoRoles { repo, roles, .. } => {
            let loaded = load_project(deps, project).await?;
            let found = find_repo(&loaded, repo)?;
            Ok(ChangeKind::SetRepoRoles {
                repo,
                name: found.name().as_str().to_owned(),
                from: found.roles().to_vec(),
                roles,
            })
        }
        ChangeKind::SetRepoAccess {
            repo,
            role,
            access,
            reset,
            ..
        } => repo_access_kind(deps, project, repo, role, access, reset).await,
        ChangeKind::SetPrimaryRepo { repo, .. } => {
            let loaded = load_project(deps, project).await?;
            let found = find_repo(&loaded, repo)?;
            Ok(ChangeKind::SetPrimaryRepo {
                repo,
                name: found.name().as_str().to_owned(),
                from: loaded.primary_repo().map(kas_domain::Repo::id),
            })
        }
        ChangeKind::CopyAttachment {
            attachment,
            repo,
            target,
            overwrite,
            ..
        } => {
            let stored = load_attachment(deps, ProjectScope::Project(project), attachment).await?;
            let filled = ChangeKind::CopyAttachment {
                attachment,
                name: stored.name().to_owned(),
                repo,
                target,
                overwrite,
            };
            filled.validate()?;
            Ok(filled)
        }
        other => Ok(other),
    }
}

/// Legacy `.env` imports, and secret proposals that bypass their own tool (the value must reach
/// the vault first).
fn refuse_removed_or_valued(kind: &ChangeKind) -> AppResult<()> {
    match kind {
        ChangeKind::ImportSecrets { .. } => Err(crate::AppError::Validation(
            super::apply_import::IMPORT_REMOVED.into(),
        )),
        ChangeKind::ProposeSecret { .. } => Err(crate::AppError::Validation(
            "propose a secret with its own tool; values never go into changeset items".into(),
        )),
        _ => Ok(()),
    }
}

/// Fills the name, the effective access now and, for a reset, the access it leads to.
async fn repo_access_kind(
    deps: &Deps,
    project: ProjectId,
    repo: RepoId,
    role: RoleName,
    access: RepoAccess,
    reset: bool,
) -> AppResult<ChangeKind> {
    let loaded = load_project(deps, project).await?;
    let found = find_repo(&loaded, repo)?;
    let access = if reset {
        loaded.default_access(found, &role)
    } else {
        access
    };
    Ok(ChangeKind::SetRepoAccess {
        repo,
        name: found.name().as_str().to_owned(),
        from: loaded.access_for(found, &role),
        role,
        access,
        reset,
    })
}

pub(super) fn find_repo(project: &Project, repo: RepoId) -> AppResult<&kas_domain::Repo> {
    let Some(found) = project.repos().iter().find(|item| item.id() == repo) else {
        return Err(crate::AppError::NotFound {
            entity: "repo",
            id: repo.to_string(),
        });
    };
    Ok(found)
}

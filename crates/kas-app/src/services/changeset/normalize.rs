//! Fill changeset fields that the proposer may omit, before classification.

use super::ChangesetTargets;
use crate::services::attachment::load_attachment;
use crate::{AppResult, Deps, ProjectScope};
use kas_domain::{ChangeAuthor, ChangeKind, ProjectId};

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

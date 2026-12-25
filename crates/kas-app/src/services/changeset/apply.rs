//! Apply one [`ChangeKind`] through the owning service and collect undo data.

use super::ChangesetTargets;
use crate::services::attachment::AttachmentService;
use crate::services::secrets::{EnvImport, EnvImportItem};
use crate::{AppError, AppResult, Deps, ProjectScope};
use kas_domain::{
    ChangeAuthor, ChangeKind, ProjectId, RuleSource, SecretId, SecretImportItem, Sender, UndoData,
};

/// Applies `kind` and returns undo data when the change can be reversed.
pub(super) async fn apply_kind(
    deps: &Deps,
    targets: &ChangesetTargets,
    project: ProjectId,
    author: &ChangeAuthor,
    kind: &ChangeKind,
) -> AppResult<Option<UndoData>> {
    match kind {
        ChangeKind::SetRoleModel { role, choice } => {
            let previous = targets.settings.role_override(project, role);
            targets
                .settings
                .set_role_override(project, role.clone(), choice.clone())
                .await?;
            Ok(Some(UndoData::RoleModel {
                role: role.clone(),
                previous,
            }))
        }
        ChangeKind::ProposeRule { input } => {
            let view = targets
                .rules
                .propose(
                    project,
                    sender_for(author),
                    RuleSource::Import,
                    input.clone(),
                )
                .await?;
            Ok(Some(UndoData::RetireRule {
                rule: view.record.id(),
            }))
        }
        ChangeKind::StartIndexing => {
            targets.memory.refresh_index(project).await?;
            Ok(None)
        }
        ChangeKind::ImportSecrets { .. } => import_secrets(targets, project, kind).await,
        ChangeKind::SetAutonomy { policy } => {
            let previous = targets.autonomy.get(project).await?.policy;
            targets.autonomy.set_policy(project, policy.clone()).await?;
            Ok(Some(UndoData::Autonomy { previous }))
        }
        ChangeKind::SetSecretRoles {
            secret,
            from,
            roles,
            ..
        } => {
            apply_secret_roles(targets, project, *secret, from, roles.clone()).await?;
            Ok(None)
        }
        ChangeKind::AddMcpServer { .. }
        | ChangeKind::SetMcpServerEnabled { .. }
        | ChangeKind::SetMcpServerRoles { .. }
        | ChangeKind::RemoveMcpServer { .. }
        | ChangeKind::AddSkill { .. }
        | ChangeKind::SetSkillRoles { .. }
        | ChangeKind::RemoveSkill { .. }
        | ChangeKind::AttachSkill { .. } => {
            super::apply_tooling::apply_tooling(targets, project, kind).await
        }
        ChangeKind::CopyAttachment {
            attachment,
            repo,
            target,
            overwrite,
            ..
        } => {
            AttachmentService::new(deps.clone())
                .copy_unpacked(
                    ProjectScope::Project(project),
                    *attachment,
                    *repo,
                    target.clone(),
                    *overwrite,
                )
                .await?;
            Ok(None)
        }
        ChangeKind::SetRepoRoles { .. }
        | ChangeKind::SetRepoAccess { .. }
        | ChangeKind::SetPrimaryRepo { .. } => {
            super::apply_repo::apply_repo(deps, project, kind).await
        }
        ChangeKind::SetProjectIcon { repo, relative } => {
            super::apply_identity::apply_icon(deps, project, author, *repo, relative).await
        }
    }
}

/// Reverses one applied item using its stored undo payload.
pub(super) async fn undo_kind(
    deps: &Deps,
    targets: &ChangesetTargets,
    project: ProjectId,
    undo: &UndoData,
) -> AppResult<()> {
    if super::apply_repo::undo_repo(deps, project, undo).await?
        || super::apply_identity::undo_icon(deps, project, undo).await?
    {
        return Ok(());
    }
    match undo {
        UndoData::RoleModel { role, previous } => {
            targets
                .settings
                .set_role_override(project, role.clone(), previous.clone())
                .await
        }
        UndoData::RetireRule { rule } => targets.rules.retire(project, *rule, None).await,
        UndoData::Autonomy { previous } => {
            targets.autonomy.set_policy(project, previous.clone()).await
        }
        UndoData::DeleteSecrets { secrets } => delete_imported(targets, project, secrets).await,
        other => {
            if super::apply_tooling::undo_tooling(targets, project, other).await? {
                Ok(())
            } else {
                Err(AppError::Validation("unsupported undo payload".into()))
            }
        }
    }
}

fn sender_for(author: &ChangeAuthor) -> Sender {
    match author {
        ChangeAuthor::Agent { agent } => Sender::Agent { id: *agent },
        ChangeAuthor::User | ChangeAuthor::Client { .. } => Sender::User,
        ChangeAuthor::System => Sender::System,
    }
}

async fn apply_secret_roles(
    targets: &ChangesetTargets,
    project: ProjectId,
    secret: SecretId,
    from: &kas_domain::RoleFilter,
    roles: kas_domain::RoleFilter,
) -> AppResult<()> {
    let current = targets
        .secrets
        .secret_meta(secret)
        .await?
        .ok_or(AppError::NotFound {
            entity: "secret",
            id: secret.to_string(),
        })?;
    if current.project() != project {
        return Err(AppError::NotFound {
            entity: "secret",
            id: secret.to_string(),
        });
    }
    if current.roles() != from {
        return Err(AppError::Validation(
            "stored secret roles no longer match `from`".into(),
        ));
    }
    targets
        .secrets
        .set_roles(crate::ProjectScope::Project(project), secret, roles)
        .await?;
    Ok(())
}

async fn import_secrets(
    targets: &ChangesetTargets,
    project: ProjectId,
    kind: &ChangeKind,
) -> AppResult<Option<UndoData>> {
    let ChangeKind::ImportSecrets {
        repo,
        relative,
        env,
        items,
        delete_source,
    } = kind
    else {
        return Err(AppError::Validation(
            "expected an import-secrets item".into(),
        ));
    };
    let result = targets
        .secrets
        .import_env(
            project,
            EnvImport {
                repo: *repo,
                relative: relative.clone(),
                env: env.clone(),
                items: items.iter().map(import_item).collect(),
                overwrite: false,
                delete_source: *delete_source,
            },
        )
        .await?;
    let listed = targets
        .secrets
        .list(project, Some(*repo), Some(env.clone()))
        .await?;
    let secrets = listed
        .into_iter()
        .filter(|secret| result.imported.iter().any(|name| name == secret.name()))
        .map(|secret| secret.id())
        .collect();
    Ok(Some(UndoData::DeleteSecrets { secrets }))
}

fn import_item(item: &SecretImportItem) -> EnvImportItem {
    EnvImportItem {
        name: item.name.clone(),
        description: item.description.clone(),
    }
}

async fn delete_imported(
    targets: &ChangesetTargets,
    project: ProjectId,
    secrets: &[SecretId],
) -> AppResult<()> {
    for id in secrets {
        match targets
            .secrets
            .delete(crate::ProjectScope::Project(project), *id)
            .await
        {
            Ok(()) | Err(AppError::NotFound { .. }) => {}
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

/// First line of an apply/undo error, used as [`kas_domain::ItemStatus::Failed`].
#[must_use]
pub(crate) fn one_line_error(err: &AppError) -> String {
    err.to_string()
        .lines()
        .next()
        .unwrap_or("apply failed")
        .to_owned()
}

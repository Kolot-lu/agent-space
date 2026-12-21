//! Apply one [`ChangeKind`] through the owning service and collect undo data.

use super::ChangesetTargets;
use crate::services::secrets::{EnvImport, EnvImportItem};
use crate::{AppError, AppResult};
use kas_domain::{
    ChangeAuthor, ChangeKind, ProjectId, RuleSource, SecretId, SecretImportItem, Sender, UndoData,
};

/// Applies `kind` and returns undo data when the change can be reversed.
pub(super) async fn apply_kind(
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
        ChangeKind::AddMcpServer { .. }
        | ChangeKind::SetMcpServerEnabled { .. }
        | ChangeKind::SetMcpServerRoles { .. }
        | ChangeKind::RemoveMcpServer { .. } => apply_tooling(targets, project, kind).await,
    }
}

async fn apply_tooling(
    targets: &ChangesetTargets,
    project: ProjectId,
    kind: &ChangeKind,
) -> AppResult<Option<UndoData>> {
    let scope = crate::ProjectScope::Project(project);
    match kind {
        ChangeKind::AddMcpServer { input } => {
            targets
                .tooling
                .add_server(scope, project, input.clone(), kas_domain::ToolSource::User)
                .await?;
            Ok(Some(UndoData::McpServerAdded {
                name: input.name().clone(),
            }))
        }
        ChangeKind::SetMcpServerEnabled { name, enabled } => {
            let previous = targets
                .tooling
                .set_server_enabled(scope, project, name, *enabled)
                .await?;
            Ok(Some(UndoData::McpServerEnabled {
                name: name.clone(),
                previous: previous.enabled(),
            }))
        }
        ChangeKind::SetMcpServerRoles { name, from, roles } => {
            let previous = targets
                .tooling
                .set_server_roles(scope, project, name, from, roles.clone())
                .await?;
            Ok(Some(UndoData::McpServerRoles {
                name: name.clone(),
                previous: previous.roles().clone(),
            }))
        }
        ChangeKind::RemoveMcpServer { name } => {
            let config = targets.tooling.remove_server(scope, project, name).await?;
            Ok(Some(UndoData::McpServerRemoved { config }))
        }
        _ => Err(AppError::Validation("expected an MCP server item".into())),
    }
}

/// Reverses one applied item using its stored undo payload.
pub(super) async fn undo_kind(
    targets: &ChangesetTargets,
    project: ProjectId,
    undo: &UndoData,
) -> AppResult<()> {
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
        UndoData::McpServerAdded { name } => {
            targets
                .tooling
                .remove_server(crate::ProjectScope::Project(project), project, name)
                .await?;
            Ok(())
        }
        UndoData::McpServerRemoved { config } => {
            targets
                .tooling
                .restore_server(crate::ProjectScope::Project(project), config.clone())
                .await
        }
        UndoData::McpServerEnabled { name, previous } => {
            targets
                .tooling
                .set_server_enabled(
                    crate::ProjectScope::Project(project),
                    project,
                    name,
                    *previous,
                )
                .await?;
            Ok(())
        }
        UndoData::McpServerRoles { name, previous } => {
            let current = targets.tooling.stored_roles(project, name).await?;
            targets
                .tooling
                .set_server_roles(
                    crate::ProjectScope::Project(project),
                    project,
                    name,
                    &current,
                    previous.clone(),
                )
                .await?;
            Ok(())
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
pub(super) fn one_line_error(err: &AppError) -> String {
    err.to_string()
        .lines()
        .next()
        .unwrap_or("apply failed")
        .to_owned()
}

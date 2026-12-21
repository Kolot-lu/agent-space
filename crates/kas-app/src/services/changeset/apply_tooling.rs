//! Apply and undo MCP-server and skill changeset items.

use super::ChangesetTargets;
use crate::{AppError, AppResult};
use kas_domain::{ChangeKind, ProjectId, UndoData};

/// Applies one tooling item and returns undo data.
pub(super) async fn apply_tooling(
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
        ChangeKind::AddSkill { input } => {
            targets
                .tooling
                .add_skill(scope, project, input.clone(), false)
                .await?;
            Ok(Some(UndoData::SkillAdded {
                name: input.name().clone(),
            }))
        }
        ChangeKind::SetSkillRoles { name, from, roles } => {
            let previous = targets
                .tooling
                .set_skill_roles(scope, project, name, from, roles.clone())
                .await?;
            Ok(Some(UndoData::SkillRoles {
                name: name.clone(),
                previous: previous.roles().clone(),
            }))
        }
        ChangeKind::RemoveSkill { name } => {
            let skill = targets
                .tooling
                .remove_skill(scope, project, name, true)
                .await?;
            Ok(Some(UndoData::SkillRemoved { skill }))
        }
        ChangeKind::AttachSkill { task, skill } => {
            let previous = targets.tooling.attach_skill(scope, *task, skill).await?;
            Ok(Some(UndoData::SkillAttached {
                task: *task,
                previous,
            }))
        }
        _ => Err(AppError::Validation("expected a tooling item".into())),
    }
}

/// Reverses one tooling undo payload. Returns `Ok(false)` when `undo` is not tooling.
pub(super) async fn undo_tooling(
    targets: &ChangesetTargets,
    project: ProjectId,
    undo: &UndoData,
) -> AppResult<bool> {
    let scope = crate::ProjectScope::Project(project);
    match undo {
        UndoData::McpServerAdded { name } => {
            targets.tooling.remove_server(scope, project, name).await?;
            Ok(true)
        }
        UndoData::McpServerRemoved { config } => {
            targets
                .tooling
                .restore_server(scope, config.clone())
                .await?;
            Ok(true)
        }
        UndoData::McpServerEnabled { name, previous } => {
            targets
                .tooling
                .set_server_enabled(scope, project, name, *previous)
                .await?;
            Ok(true)
        }
        UndoData::McpServerRoles { name, previous } => {
            let current = targets.tooling.stored_roles(project, name).await?;
            targets
                .tooling
                .set_server_roles(scope, project, name, &current, previous.clone())
                .await?;
            Ok(true)
        }
        UndoData::SkillAdded { name } => {
            targets
                .tooling
                .remove_skill(scope, project, name, true)
                .await?;
            Ok(true)
        }
        UndoData::SkillRemoved { skill } => {
            targets
                .tooling
                .restore_skill(scope, project, skill.clone())
                .await?;
            Ok(true)
        }
        UndoData::SkillRoles { name, previous } => {
            let current = targets.tooling.stored_skill_roles(project, name).await?;
            targets
                .tooling
                .set_skill_roles(scope, project, name, &current, previous.clone())
                .await?;
            Ok(true)
        }
        UndoData::SkillAttached { task, previous } => {
            targets
                .tooling
                .restore_task_skills(scope, *task, previous.clone())
                .await?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

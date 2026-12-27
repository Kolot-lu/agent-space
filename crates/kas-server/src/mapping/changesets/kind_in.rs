//! Wire change kinds → domain kinds.

use super::kind::invalid;
use crate::mapping::agent::model_choice_in;
use crate::mapping::autonomy::policy_in;
use crate::mapping::rules::rule_input_in;
use crate::mapping::settings::role_name_in;
use kas_domain::{ChangeKind, RoleName, SecretName};
use kas_protocol::{ApiError, ChangeKindDto};

/// Maps wire propose items onto domain kinds.
///
/// # Errors
/// Returns [`kas_protocol::ErrorCode::BadRequest`] when a field is invalid or an import path escapes the repo.
pub(crate) fn kinds_in(items: Vec<ChangeKindDto>) -> Result<Vec<ChangeKind>, ApiError> {
    items.into_iter().map(kind_in).collect()
}

fn kind_in(kind: ChangeKindDto) -> Result<ChangeKind, ApiError> {
    match kind {
        ChangeKindDto::SetRoleModel { role, choice } => Ok(ChangeKind::SetRoleModel {
            role: role_name_in(role)?,
            choice: choice.as_ref().map(model_choice_in).transpose()?,
        }),
        ChangeKindDto::ProposeRule { input } => Ok(ChangeKind::ProposeRule {
            input: rule_input_in(input)?,
        }),
        ChangeKindDto::StartIndexing => Ok(ChangeKind::StartIndexing),
        ChangeKindDto::ImportSecrets { .. } => Err(ApiError {
            code: kas_protocol::ErrorCode::BadRequest,
            message:
                "Import from .env files was removed. Add the secret on the Secrets screen instead."
                    .into(),
        }),
        ChangeKindDto::ImportPlan { .. } => Err(ApiError {
            code: kas_protocol::ErrorCode::BadRequest,
            message: "Plan imports are started by the coordinator with import_plan.".into(),
        }),
        ChangeKindDto::ProposeSecret { .. } => Err(ApiError {
            code: kas_protocol::ErrorCode::BadRequest,
            message: "Agents propose secrets with their own tool; add one on the Secrets screen."
                .into(),
        }),
        ChangeKindDto::SetAutonomy { policy } => Ok(ChangeKind::SetAutonomy {
            policy: policy_in(&policy)?,
        }),
        ChangeKindDto::AddMcpServer { input } => Ok(ChangeKind::AddMcpServer {
            input: super::tooling::input_in(input)?,
        }),
        ChangeKindDto::SetMcpServerEnabled { name, enabled } => {
            Ok(ChangeKind::SetMcpServerEnabled {
                name: super::tooling::server_name_in(name)?,
                enabled,
            })
        }
        ChangeKindDto::SetMcpServerRoles { name, from, roles } => {
            Ok(ChangeKind::SetMcpServerRoles {
                name: super::tooling::server_name_in(name)?,
                from: filled_from(from)?,
                roles: super::tooling::roles_in(roles)?,
            })
        }
        ChangeKindDto::SetSkillRoles { name, from, roles } => Ok(ChangeKind::SetSkillRoles {
            name: super::tooling::skill_name_in(name)?,
            from: filled_from(from)?,
            roles: super::tooling::roles_in(roles)?,
        }),
        ChangeKindDto::RemoveMcpServer { name } => Ok(ChangeKind::RemoveMcpServer {
            name: super::tooling::server_name_in(name)?,
        }),
        ChangeKindDto::AddSkill { input } => Ok(ChangeKind::AddSkill {
            input: super::tooling::skill_input_in(input)?,
        }),
        ChangeKindDto::RemoveSkill { name } => Ok(ChangeKind::RemoveSkill {
            name: super::tooling::skill_name_in(name)?,
        }),
        ChangeKindDto::AttachSkill { task, skill } => Ok(ChangeKind::AttachSkill {
            task: crate::mapping::ids::parse_task_id(&task)?,
            skill: super::tooling::skill_name_in(skill)?,
        }),
        ChangeKindDto::SetSecretRoles {
            secret,
            name,
            from,
            roles,
        } => Ok(ChangeKind::SetSecretRoles {
            secret: crate::mapping::ids::parse_secret_id(&secret)?,
            name: SecretName::new(name).map_err(|err| invalid(&err))?,
            from: filled_from(from)?,
            roles: super::tooling::roles_in(roles)?,
        }),
        ChangeKindDto::CopyAttachment {
            attachment,
            name,
            repo,
            target,
            overwrite,
        } => super::kind_import::copy_in(&attachment, name, &repo, target, overwrite),
        other => repo_kind_in(other),
    }
}

fn repo_kind_in(kind: ChangeKindDto) -> Result<ChangeKind, ApiError> {
    match kind {
        ChangeKindDto::SetRepoRoles {
            repo,
            name,
            from,
            roles,
        } => Ok(ChangeKind::SetRepoRoles {
            repo: crate::mapping::ids::parse_repo_id(&repo)?,
            name,
            from: role_names_in(from.unwrap_or_default())?,
            roles: role_names_in(roles)?,
        }),
        ChangeKindDto::SetRepoAccess {
            repo,
            name,
            role,
            from,
            access,
            reset,
        } => Ok(ChangeKind::SetRepoAccess {
            repo: crate::mapping::ids::parse_repo_id(&repo)?,
            name,
            role: role_name_in(role)?,
            from: crate::mapping::repo_access_in(from.unwrap_or(kas_protocol::RepoAccess::None)),
            access: crate::mapping::repo_access_in(access),
            reset,
        }),
        ChangeKindDto::SetPrimaryRepo { repo, name, from } => Ok(ChangeKind::SetPrimaryRepo {
            repo: crate::mapping::ids::parse_repo_id(&repo)?,
            name,
            from: from
                .as_ref()
                .map(crate::mapping::ids::parse_repo_id)
                .transpose()?,
        }),
        ChangeKindDto::SetProjectIcon { repo, relative } => {
            let kind = ChangeKind::SetProjectIcon {
                repo: crate::mapping::ids::parse_repo_id(&repo)?,
                relative: relative.into(),
            };
            kind.validate().map_err(|err| ApiError {
                code: kas_protocol::ErrorCode::BadRequest,
                message: err.to_string(),
            })?;
            Ok(kind)
        }
        _ => Err(ApiError {
            code: kas_protocol::ErrorCode::BadRequest,
            message: "unexpected change kind".into(),
        }),
    }
}

fn filled_from(
    from: Option<kas_protocol::RoleFilterDto>,
) -> Result<kas_domain::RoleFilter, ApiError> {
    match from {
        Some(filter) => super::tooling::roles_in(filter),
        None => Ok(kas_domain::RoleFilter::All),
    }
}

fn role_names_in(roles: Vec<String>) -> Result<Vec<RoleName>, ApiError> {
    roles.into_iter().map(role_name_in).collect()
}

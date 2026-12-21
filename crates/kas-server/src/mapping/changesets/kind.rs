//! Change kind and changeset DTO mapping.

use super::{author_out, item_out};
use crate::mapping::agent::{model_choice, model_choice_in};
use crate::mapping::autonomy::policy_in;
use crate::mapping::ids::parse_repo_id;
use crate::mapping::rules::{rule_input_in, rule_scope_out};
use crate::mapping::settings::role_name_in;
use crate::mapping::time::unix_millis;
use kas_domain::{self as domain, ChangeKind, Changeset, SecretEnv, SecretImportItem, SecretName};
use kas_protocol::{
    self as wire, ApiError, ChangeKindDto, ChangesetDto, EnvImportItemDto, ErrorCode, RuleInput,
};
use std::path::{Component, Path, PathBuf};

/// Maps a domain changeset onto the wire DTO.
#[must_use]
pub(crate) fn changeset(sheet: &Changeset) -> ChangesetDto {
    ChangesetDto {
        id: wire::ChangesetId::new(sheet.id().to_string()),
        project: wire::ProjectId::new(sheet.project().to_string()),
        author: author_out(sheet.author()),
        reason: sheet.reason().to_owned(),
        created_at: unix_millis(sheet.created_at()),
        items: sheet.items().iter().map(item_out).collect(),
    }
}

/// Parses a wire changeset id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_changeset_id(id: &wire::ChangesetId) -> Result<domain::ChangesetId, ApiError> {
    id.as_str().parse().map_err(|_| ApiError {
        code: ErrorCode::BadRequest,
        message: format!("invalid changeset id `{}`", id.as_str()),
    })
}

/// Maps wire propose items onto domain kinds.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when a field is invalid or an import path escapes the repo.
pub(crate) fn kinds_in(items: Vec<ChangeKindDto>) -> Result<Vec<ChangeKind>, ApiError> {
    items.into_iter().map(kind_in).collect()
}

pub(super) fn kind_out(kind: &ChangeKind) -> ChangeKindDto {
    match kind {
        ChangeKind::SetRoleModel { role, choice } => ChangeKindDto::SetRoleModel {
            role: role.as_str().to_owned(),
            choice: choice.as_ref().map(model_choice),
        },
        ChangeKind::ProposeRule { input } => ChangeKindDto::ProposeRule {
            input: rule_input_out(input),
        },
        ChangeKind::StartIndexing => ChangeKindDto::StartIndexing,
        ChangeKind::ImportSecrets {
            repo,
            relative,
            env,
            items,
            delete_source,
        } => ChangeKindDto::ImportSecrets {
            repo: wire::RepoId::new(repo.to_string()),
            relative: relative.to_string_lossy().into_owned(),
            env: env.as_str().to_owned(),
            items: items.iter().map(import_item_out).collect(),
            delete_source: *delete_source,
        },
        ChangeKind::SetAutonomy { policy } => ChangeKindDto::SetAutonomy {
            policy: policy_out(policy),
        },
        ChangeKind::AddMcpServer { input } => ChangeKindDto::AddMcpServer {
            input: super::tooling::input_out(input),
        },
        ChangeKind::SetMcpServerEnabled { name, enabled } => ChangeKindDto::SetMcpServerEnabled {
            name: name.as_str().to_owned(),
            enabled: *enabled,
        },
        ChangeKind::SetMcpServerRoles { name, from, roles } => {
            let (from, roles) = role_pair(from, roles);
            ChangeKindDto::SetMcpServerRoles {
                name: name.as_str().to_owned(),
                from,
                roles,
            }
        }
        ChangeKind::SetSkillRoles { name, from, roles } => {
            let (from, roles) = role_pair(from, roles);
            ChangeKindDto::SetSkillRoles {
                name: name.as_str().to_owned(),
                from,
                roles,
            }
        }
        ChangeKind::RemoveMcpServer { name } => ChangeKindDto::RemoveMcpServer {
            name: name.as_str().to_owned(),
        },
        ChangeKind::AddSkill { input } => ChangeKindDto::AddSkill {
            input: super::tooling::skill_input_out(input),
        },
        ChangeKind::RemoveSkill { name } => ChangeKindDto::RemoveSkill {
            name: name.as_str().to_owned(),
        },
        ChangeKind::AttachSkill { task, skill } => ChangeKindDto::AttachSkill {
            task: wire::TaskId::new(task.to_string()),
            skill: skill.as_str().to_owned(),
        },
        ChangeKind::SetSecretRoles {
            secret,
            name,
            from,
            roles,
        } => {
            let (from, roles) = role_pair(from, roles);
            ChangeKindDto::SetSecretRoles {
                secret: wire::SecretId::new(secret.to_string()),
                name: name.as_str().to_owned(),
                from,
                roles,
            }
        }
    }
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
        ChangeKindDto::ImportSecrets {
            repo,
            relative,
            env,
            items,
            delete_source,
        } => import_in(&repo, relative, env, items, delete_source),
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
    }
}

fn import_in(
    repo: &wire::RepoId,
    relative: String,
    env: String,
    items: Vec<EnvImportItemDto>,
    delete_source: bool,
) -> Result<ChangeKind, ApiError> {
    reject_escape(&relative)?;
    Ok(ChangeKind::ImportSecrets {
        repo: parse_repo_id(repo)?,
        relative: PathBuf::from(relative),
        env: SecretEnv::new(env).map_err(|err| invalid(&err))?,
        items: items
            .into_iter()
            .map(|item| {
                Ok(SecretImportItem {
                    name: SecretName::new(item.name).map_err(|err| invalid(&err))?,
                    description: item.description,
                })
            })
            .collect::<Result<_, _>>()?,
        delete_source,
    })
}

fn reject_escape(relative: &str) -> Result<(), ApiError> {
    for part in Path::new(relative).components() {
        match part {
            Component::RootDir | Component::Prefix(_) | Component::ParentDir => {
                return Err(ApiError {
                    code: ErrorCode::BadRequest,
                    message: "ImportSecrets path must be relative to the repo".into(),
                });
            }
            Component::CurDir | Component::Normal(_) => {}
        }
    }
    Ok(())
}

fn import_item_out(item: &SecretImportItem) -> EnvImportItemDto {
    EnvImportItemDto {
        name: item.name.as_str().to_owned(),
        description: item.description.clone(),
    }
}

fn rule_input_out(input: &domain::RuleInput) -> RuleInput {
    RuleInput {
        title: input.title.clone(),
        body: input.body.clone(),
        scope: rule_scope_out(&input.scope),
        tags: input.tags.clone(),
        reason: input.reason.clone(),
    }
}

fn policy_out(policy: &domain::AutonomyPolicy) -> wire::AutonomyPolicy {
    wire::AutonomyPolicy {
        mode: match policy.mode() {
            domain::AutonomyMode::Manual => wire::AutonomyMode::Manual,
            domain::AutonomyMode::Semi => wire::AutonomyMode::Semi,
            domain::AutonomyMode::Auto => wire::AutonomyMode::Auto,
        },
        max_consecutive_failures: policy.max_consecutive_failures(),
        budget: wire::Budget {
            max_tokens: policy.budget().max_tokens,
            max_minutes: policy.budget().max_minutes,
        },
    }
}

fn role_pair(
    from: &kas_domain::RoleFilter,
    roles: &kas_domain::RoleFilter,
) -> (
    Option<kas_protocol::RoleFilterDto>,
    kas_protocol::RoleFilterDto,
) {
    (
        Some(super::tooling::roles_out(from)),
        super::tooling::roles_out(roles),
    )
}

fn filled_from(
    from: Option<kas_protocol::RoleFilterDto>,
) -> Result<kas_domain::RoleFilter, ApiError> {
    match from {
        Some(filter) => super::tooling::roles_in(filter),
        None => Ok(kas_domain::RoleFilter::All),
    }
}

fn invalid(err: &domain::DomainError) -> ApiError {
    ApiError {
        code: ErrorCode::BadRequest,
        message: err.to_string(),
    }
}

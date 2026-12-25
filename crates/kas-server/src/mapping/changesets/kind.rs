//! Change kind and changeset DTO mapping.

use super::{author_out, item_out};
use crate::mapping::agent::model_choice;
use crate::mapping::rules::rule_scope_out;
use crate::mapping::time::unix_millis;
use kas_domain::{self as domain, ChangeKind, Changeset};
use kas_protocol::{self as wire, ApiError, ChangeKindDto, ChangesetDto, ErrorCode, RuleInput};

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
            items: items
                .iter()
                .map(super::kind_import::import_item_out)
                .collect(),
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
        ChangeKind::CopyAttachment {
            attachment,
            name,
            repo,
            target,
            overwrite,
        } => ChangeKindDto::CopyAttachment {
            attachment: wire::AttachmentId::new(attachment.to_string()),
            name: name.clone(),
            repo: wire::RepoId::new(repo.to_string()),
            target: target.to_string_lossy().into_owned(),
            overwrite: *overwrite,
        },
        ChangeKind::SetRepoRoles { .. }
        | ChangeKind::SetRepoAccess { .. }
        | ChangeKind::SetPrimaryRepo { .. } => repo_kind_out(kind),
        ChangeKind::ProposeSecret { .. } => super::kind_import::proposed_secret_out(kind),
        ChangeKind::SetProjectIcon { repo, relative } => ChangeKindDto::SetProjectIcon {
            repo: wire::RepoId::new(repo.to_string()),
            relative: relative.to_string_lossy().into_owned(),
        },
    }
}

fn repo_kind_out(kind: &ChangeKind) -> ChangeKindDto {
    if let ChangeKind::SetRepoRoles {
        repo,
        name,
        from,
        roles,
    } = kind
    {
        return ChangeKindDto::SetRepoRoles {
            repo: wire::RepoId::new(repo.to_string()),
            name: name.clone(),
            from: Some(from.iter().map(|role| role.as_str().to_owned()).collect()),
            roles: roles.iter().map(|role| role.as_str().to_owned()).collect(),
        };
    }
    if let ChangeKind::SetRepoAccess {
        repo,
        name,
        role,
        from,
        access,
    } = kind
    {
        return ChangeKindDto::SetRepoAccess {
            repo: wire::RepoId::new(repo.to_string()),
            name: name.clone(),
            role: role.as_str().to_owned(),
            from: Some(crate::mapping::repo_access_out(*from)),
            access: crate::mapping::repo_access_out(*access),
        };
    }
    let ChangeKind::SetPrimaryRepo { repo, name, from } = kind else {
        return kind_out(kind);
    };
    ChangeKindDto::SetPrimaryRepo {
        repo: wire::RepoId::new(repo.to_string()),
        name: name.clone(),
        from: from.map(|id| wire::RepoId::new(id.to_string())),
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

pub(super) fn invalid(err: &domain::DomainError) -> ApiError {
    ApiError {
        code: ErrorCode::BadRequest,
        message: err.to_string(),
    }
}

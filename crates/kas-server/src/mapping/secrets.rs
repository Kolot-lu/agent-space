//! Secret metadata DTOs. Values never leave the vault.

use super::ids::{parse_repo_id, parse_secret_id};
use super::time::unix_millis;
use super::tooling::roles_out;
use kas_app::NewSecret;
use kas_domain::{self as domain, SecretEnv, SecretName, SecretUse, SecretValue};
use kas_protocol::{
    self as wire, ApiError, ErrorCode, RoleFilterDto, SecretDto, SecretScopeDto, SecretUseDto,
};

/// Maps domain secret metadata onto the wire DTO.
#[must_use]
pub(crate) fn secret(secret: &domain::Secret) -> SecretDto {
    SecretDto {
        id: wire::SecretId::new(secret.id().to_string()),
        project: wire::ProjectId::new(secret.project().to_string()),
        name: secret.name().as_str().to_owned(),
        description: secret.description().to_owned(),
        scope: scope_out(secret.scope()),
        env: secret.env().as_str().to_owned(),
        roles: roles_out(secret.roles()),
        created_at: unix_millis(secret.created_at()),
        updated_at: unix_millis(secret.updated_at()),
        source: secret.source().map(str::to_owned),
    }
}

/// Maps one audit row onto the wire DTO. Names are looked up by the caller.
#[must_use]
pub(crate) fn secret_use(
    used: &SecretUse,
    secret_name: String,
    agent_name: Option<String>,
) -> SecretUseDto {
    SecretUseDto {
        secret: wire::SecretId::new(used.secret().to_string()),
        secret_name,
        agent: used.agent().map(|id| wire::AgentId::new(id.to_string())),
        agent_name,
        command: used.command().map(str::to_owned),
        at: unix_millis(used.at()),
        task: used.task().map(|id| wire::TaskId::new(id.to_string())),
        outcome: outcome_out(used.outcome()),
    }
}

fn outcome_out(outcome: domain::SecretUseOutcome) -> wire::SecretUseOutcomeDto {
    match outcome {
        domain::SecretUseOutcome::Injected => wire::SecretUseOutcomeDto::Injected,
        domain::SecretUseOutcome::WaitingForUser => wire::SecretUseOutcomeDto::WaitingForUser,
        domain::SecretUseOutcome::Denied => wire::SecretUseOutcomeDto::Denied,
    }
}

/// Builds a create request from wire fields.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when name, env, scope or value is invalid.
pub(crate) fn create_in(
    name: &str,
    description: String,
    scope: &SecretScopeDto,
    env: &str,
    value: &str,
    roles: Option<RoleFilterDto>,
) -> Result<(NewSecret, SecretValue), ApiError> {
    let roles = match roles {
        Some(filter) => Some(super::roles_in(filter)?),
        None => None,
    };
    Ok((
        NewSecret {
            name: name_in(name)?,
            description,
            scope: scope_in(scope)?,
            env: env_in(env)?,
            roles,
        },
        value_in(value)?,
    ))
}

/// Parses an optional list filter env label.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the label is invalid.
pub(crate) fn opt_env(env: Option<&str>) -> Result<Option<SecretEnv>, ApiError> {
    env.map(env_in).transpose()
}

/// Parses a wire secret id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn secret_id(id: &wire::SecretId) -> Result<domain::SecretId, ApiError> {
    parse_secret_id(id)
}

/// Optional description and vault value for [`kas_app::SecretsService::update`].
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when a new value is empty.
pub(crate) fn update_in(
    description: Option<String>,
    value: Option<&wire::SensitiveString>,
) -> Result<(Option<String>, Option<SecretValue>), ApiError> {
    let value = match value {
        Some(raw) => Some(value_in(raw.as_str())?),
        None => None,
    };
    Ok((description, value))
}

pub(crate) fn scope_out(scope: domain::SecretScope) -> SecretScopeDto {
    match scope {
        domain::SecretScope::Project => SecretScopeDto::Project,
        domain::SecretScope::Repo { repo } => SecretScopeDto::Repo {
            repo: wire::RepoId::new(repo.to_string()),
        },
    }
}

fn scope_in(scope: &SecretScopeDto) -> Result<domain::SecretScope, ApiError> {
    match scope {
        SecretScopeDto::Project => Ok(domain::SecretScope::Project),
        SecretScopeDto::Repo { repo } => Ok(domain::SecretScope::Repo {
            repo: parse_repo_id(repo)?,
        }),
    }
}

fn name_in(name: &str) -> Result<SecretName, ApiError> {
    SecretName::new(name).map_err(|err| invalid(&err))
}

fn env_in(env: &str) -> Result<SecretEnv, ApiError> {
    SecretEnv::new(env).map_err(|err| invalid(&err))
}

fn value_in(value: &str) -> Result<SecretValue, ApiError> {
    SecretValue::new(value).map_err(|err| invalid(&err))
}

fn invalid(err: &domain::DomainError) -> ApiError {
    ApiError {
        code: ErrorCode::BadRequest,
        message: err.to_string(),
    }
}

//! Agent DTOs and spawn-field parsing.

use kas_app::AppError;
use kas_domain::{self as domain, DomainError};
use kas_protocol::{
    self as wire, Agent, AgentKind, AgentRemoval, AgentStatus, AgentWorkspace, ApiError,
    ModelChoice, PermissionMode, TokenUsage, UnsavedCheckout,
};

use super::command::command_run;
use super::error::api_error;
use super::time::unix_millis;

/// Domain fields extracted from a wire [`wire::NewAgent`] spawn payload.
pub(crate) struct SpawnFields {
    pub(crate) name: domain::AgentName,
    pub(crate) role: domain::RoleName,
    pub(crate) kind: domain::AgentKind,
    pub(crate) model: domain::ModelChoice,
    pub(crate) permission_mode: domain::PermissionMode,
}

/// Maps wire spawn parameters onto domain value types.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when any field fails domain validation.
pub(crate) fn spawn_fields(agent: &wire::NewAgent) -> Result<SpawnFields, ApiError> {
    let name = domain::AgentName::new(agent.name.clone()).map_err(domain_field_error)?;
    let role = domain::RoleName::new(agent.role.clone()).map_err(domain_field_error)?;
    let kind = match agent.kind {
        AgentKind::Coordinator => domain::AgentKind::Coordinator,
        AgentKind::Worker => domain::AgentKind::Worker,
    };
    Ok(SpawnFields {
        name,
        role,
        kind,
        model: model_choice_in(&agent.model)?,
        permission_mode: permission_mode_in(agent.permission_mode),
    })
}

/// Maps a wire permission mode onto the domain enum.
#[must_use]
pub(crate) fn permission_mode_in(mode: PermissionMode) -> domain::PermissionMode {
    match mode {
        PermissionMode::Manual => domain::PermissionMode::Manual,
        PermissionMode::AcceptEdits => domain::PermissionMode::AcceptEdits,
        PermissionMode::Auto => domain::PermissionMode::Auto,
    }
}

fn domain_field_error(err: DomainError) -> ApiError {
    api_error(AppError::Domain(err))
}

/// Maps a domain agent to the wire DTO.
#[must_use]
pub(crate) fn agent(agent: &domain::Agent) -> Agent {
    Agent {
        id: wire::AgentId::new(agent.id().to_string()),
        project_id: wire::ProjectId::new(agent.project_id().to_string()),
        name: agent.name().as_str().to_owned(),
        role: agent.role().as_str().to_owned(),
        kind: match agent.kind() {
            domain::AgentKind::Coordinator => AgentKind::Coordinator,
            domain::AgentKind::Worker => AgentKind::Worker,
        },
        model: model_choice(agent.model()),
        permission_mode: match agent.permission_mode() {
            domain::PermissionMode::Manual => PermissionMode::Manual,
            domain::PermissionMode::AcceptEdits => PermissionMode::AcceptEdits,
            domain::PermissionMode::Auto => PermissionMode::Auto,
        },
        status: agent_status(agent.status()),
        session_id: agent.session_id().map(|id| id.as_str().to_owned()),
        workspace: agent.workspace().map(agent_workspace),
        token_usage: token_usage(agent.token_usage()),
        context_usage: agent.context_usage().map(|context| wire::ContextUsage {
            used_tokens: context.used_tokens,
            window_tokens: context.window_tokens,
        }),
        removed_at: agent.removed_at().map(unix_millis),
    }
}

fn agent_workspace(workspace: &domain::AgentWorkspace) -> AgentWorkspace {
    match workspace {
        domain::AgentWorkspace::InPlace { cwd } => AgentWorkspace::InPlace {
            cwd: cwd.to_string_lossy().into_owned(),
        },
        domain::AgentWorkspace::Worktree {
            cwd,
            repo,
            others,
            read_only,
        } => AgentWorkspace::Worktree {
            cwd: cwd.to_string_lossy().into_owned(),
            repo: repo.to_string(),
            others: others.iter().map(checkout_dto).collect(),
            read_only: read_only.iter().map(checkout_dto).collect(),
        },
        domain::AgentWorkspace::ReadOnly { cwd, read_only } => AgentWorkspace::ReadOnly {
            cwd: cwd.to_string_lossy().into_owned(),
            read_only: read_only.iter().map(checkout_dto).collect(),
        },
    }
}

fn checkout_dto(checkout: &domain::RepoCheckout) -> wire::RepoCheckout {
    wire::RepoCheckout {
        repo: checkout.repo.to_string(),
        path: checkout.path.to_string_lossy().into_owned(),
    }
}

/// Maps the answer of an agent removal.
#[must_use]
pub(crate) fn agent_removal(removal: &kas_app::AgentRemoval) -> AgentRemoval {
    AgentRemoval {
        removed: removal.removed,
        unsaved: removal
            .unsaved
            .iter()
            .map(|checkout| UnsavedCheckout {
                repo: wire::RepoId::new(checkout.repo.to_string()),
                path: checkout.path.display().to_string(),
                branch: checkout.work.branch.clone(),
                files: checkout.work.files.clone(),
                file_count: checkout.work.file_count,
                commits: checkout.work.commits.clone(),
                commit_count: checkout.work.commit_count,
                problem: checkout.problem.clone(),
            })
            .collect(),
        running: removal.running.iter().map(command_run).collect(),
    }
}

/// Maps a domain model choice onto the wire DTO.
#[must_use]
pub(crate) fn model_choice(model: &domain::ModelChoice) -> ModelChoice {
    ModelChoice {
        provider: model.provider.as_str().to_owned(),
        model: model.model.as_str().to_owned(),
        reasoning_effort: model
            .reasoning_effort
            .as_ref()
            .map(|effort| effort.as_str().to_owned()),
    }
}

/// Parses a wire model choice into the domain type.
///
/// # Errors
/// Returns a wire [`ApiError`] when any field fails domain validation.
pub(crate) fn model_choice_in(model: &ModelChoice) -> Result<domain::ModelChoice, ApiError> {
    let provider = domain::ProviderId::new(model.provider.clone()).map_err(domain_field_error)?;
    let model_id = domain::ModelId::new(model.model.clone()).map_err(domain_field_error)?;
    let reasoning_effort = match &model.reasoning_effort {
        Some(effort) => {
            Some(domain::ReasoningEffort::new(effort.clone()).map_err(domain_field_error)?)
        }
        None => None,
    };
    Ok(domain::ModelChoice {
        provider,
        model: model_id,
        reasoning_effort,
    })
}

pub(super) fn token_usage(usage: domain::TokenUsage) -> TokenUsage {
    TokenUsage {
        input: usage.input,
        output: usage.output,
        cache_read: usage.cache_read,
        cache_write: usage.cache_write,
    }
}

fn agent_status(status: &domain::AgentStatus) -> AgentStatus {
    match status {
        domain::AgentStatus::Created => AgentStatus::Created,
        domain::AgentStatus::Starting => AgentStatus::Starting,
        domain::AgentStatus::Idle => AgentStatus::Idle,
        domain::AgentStatus::Running => AgentStatus::Running,
        domain::AgentStatus::WaitingPermission => AgentStatus::WaitingPermission,
        domain::AgentStatus::WaitingLimit {
            provider,
            resets_at,
        } => AgentStatus::WaitingLimit {
            provider: provider.as_str().to_owned(),
            resets_at: resets_at.map(unix_millis),
        },
        domain::AgentStatus::Pausing => AgentStatus::Pausing,
        domain::AgentStatus::Paused => AgentStatus::Paused,
        domain::AgentStatus::Stopped => AgentStatus::Stopped,
        domain::AgentStatus::Failed { reason } => AgentStatus::Failed {
            reason: reason.clone(),
        },
        domain::AgentStatus::Asleep => AgentStatus::Asleep,
    }
}

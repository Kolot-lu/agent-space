//! Domain / app ↔ protocol DTO mapping (only place this conversion is allowed).

use as_app::{AppError, AppEvent};
use as_domain::{self as domain, DomainError};
use as_protocol::{
    self as wire, Agent, AgentEvent, AgentEventKind, AgentKind, AgentStatus, Answerer, ApiError,
    ErrorCode, Event, Message, MessageKind, ModelChoice, PermissionMode, PermissionOption,
    PermissionOptionKind, PermissionRequest, PermissionStatus, PlanEntry, PlanEntryStatus, Project,
    ProjectRepo, Recipient, ResumeStatus, Sender, StopReason, Task, TaskSpec, TaskStatus,
    TokenUsage, ToolCallStatus, ToolKind, UnixMillis,
};
use time::OffsetDateTime;

/// Maps an application error onto the wire [`ApiError`].
#[must_use]
pub(crate) fn api_error(err: AppError) -> ApiError {
    match err {
        AppError::Domain(domain) => domain_api_error(domain),
        AppError::NotFound { entity, id } => ApiError {
            code: ErrorCode::NotFound,
            message: format!("{entity} `{id}` not found"),
        },
        AppError::AlreadyExists { entity, id } => ApiError {
            code: ErrorCode::AlreadyExists,
            message: format!("{entity} `{id}` already exists"),
        },
        AppError::Storage(message) => ApiError {
            code: ErrorCode::Internal,
            message,
        },
        AppError::Provider(message) => ApiError {
            code: ErrorCode::ProviderUnavailable,
            message,
        },
        AppError::Runtime(message) | AppError::Validation(message) => ApiError {
            code: ErrorCode::BadRequest,
            message,
        },
        AppError::Busy(message) => ApiError {
            code: ErrorCode::InvalidTransition,
            message,
        },
    }
}

fn domain_api_error(err: DomainError) -> ApiError {
    match err {
        DomainError::Invalid { field, reason } => ApiError {
            code: ErrorCode::BadRequest,
            message: format!("invalid {field}: {reason}"),
        },
        DomainError::InvalidTransition {
            machine,
            from,
            command,
        } => ApiError {
            code: ErrorCode::InvalidTransition,
            message: format!("{machine} cannot apply `{command}` in state `{from}`"),
        },
        DomainError::UnknownPermissionOption { option_id } => ApiError {
            code: ErrorCode::BadRequest,
            message: format!("permission option `{option_id}` is not offered"),
        },
        DomainError::PermissionAlreadyResolved => ApiError {
            code: ErrorCode::InvalidTransition,
            message: "permission request is already resolved".into(),
        },
    }
}

/// Wire failure used until remaining mailbox/doctor commands are wired.
#[must_use]
pub(crate) fn not_wired(command: &str) -> ApiError {
    ApiError {
        code: ErrorCode::ProviderUnavailable,
        message: format!("{command} is not wired yet"),
    }
}

/// Parses a wire project id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_project_id(id: &wire::ProjectId) -> Result<domain::ProjectId, ApiError> {
    parse_uuid_id(id.as_str(), "project")
}

/// Parses a wire agent id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_agent_id(id: &wire::AgentId) -> Result<domain::AgentId, ApiError> {
    parse_uuid_id(id.as_str(), "agent")
}

/// Parses a wire permission-request id into a domain id.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the string is not a UUID.
pub(crate) fn parse_permission_request_id(
    id: &wire::PermissionRequestId,
) -> Result<domain::PermissionRequestId, ApiError> {
    parse_uuid_id(id.as_str(), "permission request")
}

fn parse_uuid_id<T: std::str::FromStr>(raw: &str, label: &str) -> Result<T, ApiError> {
    raw.parse().map_err(|_| ApiError {
        code: ErrorCode::BadRequest,
        message: format!("invalid {label} id `{raw}`"),
    })
}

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
    let provider =
        domain::ProviderId::new(agent.model.provider.clone()).map_err(domain_field_error)?;
    let model_id = domain::ModelId::new(agent.model.model.clone()).map_err(domain_field_error)?;
    let reasoning_effort = match &agent.model.reasoning_effort {
        Some(effort) => {
            Some(domain::ReasoningEffort::new(effort.clone()).map_err(domain_field_error)?)
        }
        None => None,
    };
    Ok(SpawnFields {
        name,
        role,
        kind,
        model: domain::ModelChoice {
            provider,
            model: model_id,
            reasoning_effort,
        },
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

/// Maps a domain project to the wire DTO.
#[must_use]
pub(crate) fn project(project: &domain::Project) -> Project {
    Project {
        id: wire::ProjectId::new(project.id().to_string()),
        name: project.name().as_str().to_owned(),
        created_at: unix_millis(project.created_at()),
        repos: project.repos().iter().map(project_repo).collect(),
    }
}

fn project_repo(repo: &domain::Repo) -> ProjectRepo {
    ProjectRepo {
        id: wire::RepoId::new(repo.id().to_string()),
        name: repo.name().as_str().to_owned(),
        path: repo.path().to_string_lossy().into_owned(),
        default_branch: repo.default_branch().to_owned(),
    }
}

/// Maps a domain task to the wire DTO.
#[must_use]
pub(crate) fn task(task: &domain::Task) -> Task {
    Task {
        id: wire::TaskId::new(task.id().to_string()),
        project_id: wire::ProjectId::new(task.project_id().to_string()),
        phase_id: task.phase_id().map(|id| wire::PhaseId::new(id.to_string())),
        title: task.title().as_str().to_owned(),
        spec: task_spec(task.spec()),
        role: task.role().as_str().to_owned(),
        status: task_status(task.status()),
        assignee: task.assignee().map(|id| wire::AgentId::new(id.to_string())),
        depends_on: task
            .depends_on()
            .iter()
            .map(|id| wire::TaskId::new(id.to_string()))
            .collect(),
        active_ms: u64::try_from(task.time_active().as_millis()).unwrap_or(u64::MAX),
        summary: task.summary().map(str::to_owned),
    }
}

fn task_spec(spec: &domain::TaskSpec) -> TaskSpec {
    TaskSpec {
        description: spec.description.clone(),
        steps: spec.steps.clone(),
        files: spec.files.clone(),
        acceptance: spec.acceptance.clone(),
    }
}

fn task_status(status: &domain::TaskStatus) -> TaskStatus {
    match status {
        domain::TaskStatus::Todo => TaskStatus::Todo,
        domain::TaskStatus::InProgress => TaskStatus::InProgress,
        domain::TaskStatus::Review => TaskStatus::Review,
        domain::TaskStatus::Done => TaskStatus::Done,
        domain::TaskStatus::Blocked { resume_to } => TaskStatus::Blocked {
            resume_to: match resume_to {
                domain::ResumeStatus::Todo => ResumeStatus::Todo,
                domain::ResumeStatus::InProgress => ResumeStatus::InProgress,
                domain::ResumeStatus::Review => ResumeStatus::Review,
            },
        },
    }
}

/// Maps an application event onto a wire push event.
#[must_use]
pub(crate) fn event(event: AppEvent) -> Event {
    match event {
        AppEvent::ProjectSaved { project: p } => Event::ProjectSaved {
            project: project(&p),
        },
        AppEvent::ProjectDeleted { id } => Event::ProjectDeleted {
            id: wire::ProjectId::new(id.to_string()),
        },
        AppEvent::AgentSaved { agent: a } => Event::AgentSaved { agent: agent(&a) },
        AppEvent::AgentDeleted { id } => Event::AgentDeleted {
            id: wire::AgentId::new(id.to_string()),
        },
        AppEvent::AgentEventAppended { event: e } => Event::AgentEventAppended {
            event: agent_event(&e),
        },
        AppEvent::TaskSaved { task: t } => Event::TaskSaved { task: task(&t) },
        AppEvent::TaskDeleted { id } => Event::TaskDeleted {
            id: wire::TaskId::new(id.to_string()),
        },
        AppEvent::MessageSaved { message: m } => Event::MessageSaved {
            message: message(&m),
        },
        AppEvent::PermissionSaved { request: r } => Event::PermissionSaved {
            request: permission_request(&r),
        },
    }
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
        worktree_path: agent
            .worktree_path()
            .map(|path| path.to_string_lossy().into_owned()),
        token_usage: token_usage(agent.token_usage()),
    }
}

fn model_choice(model: &domain::ModelChoice) -> ModelChoice {
    ModelChoice {
        provider: model.provider.as_str().to_owned(),
        model: model.model.as_str().to_owned(),
        reasoning_effort: model
            .reasoning_effort
            .as_ref()
            .map(|effort| effort.as_str().to_owned()),
    }
}

fn token_usage(usage: domain::TokenUsage) -> TokenUsage {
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
    }
}

fn message(message: &domain::Message) -> Message {
    Message {
        id: wire::MessageId::new(message.id().to_string()),
        project_id: wire::ProjectId::new(message.project_id().to_string()),
        from: match message.from() {
            domain::Sender::Agent { id } => Sender::Agent {
                id: wire::AgentId::new(id.to_string()),
            },
            domain::Sender::User => Sender::User,
            domain::Sender::System => Sender::System,
        },
        to: match message.to() {
            domain::Recipient::Agent { id } => Recipient::Agent {
                id: wire::AgentId::new(id.to_string()),
            },
            domain::Recipient::Role { name } => Recipient::Role {
                name: name.as_str().to_owned(),
            },
            domain::Recipient::Broadcast => Recipient::Broadcast,
        },
        kind: match message.kind() {
            domain::MessageKind::Question => MessageKind::Question,
            domain::MessageKind::Answer => MessageKind::Answer,
            domain::MessageKind::Handoff => MessageKind::Handoff,
            domain::MessageKind::ContractChanged => MessageKind::ContractChanged,
            domain::MessageKind::Note => MessageKind::Note,
        },
        subject: message.subject().to_owned(),
        body: message.body().to_owned(),
        reply_to: message
            .reply_to()
            .map(|id| wire::MessageId::new(id.to_string())),
        created_at: unix_millis(message.created_at()),
        read_at: message.read_at().map(unix_millis),
    }
}

fn permission_request(request: &domain::PermissionRequest) -> PermissionRequest {
    PermissionRequest {
        id: wire::PermissionRequestId::new(request.id().to_string()),
        agent_id: wire::AgentId::new(request.agent_id().to_string()),
        tool_title: request.tool_title().to_owned(),
        description: request.description().to_owned(),
        options: request
            .options()
            .iter()
            .map(|option| PermissionOption {
                id: option.id.clone(),
                label: option.label.clone(),
                kind: match option.kind {
                    domain::PermissionOptionKind::AllowOnce => PermissionOptionKind::AllowOnce,
                    domain::PermissionOptionKind::AllowAlways => PermissionOptionKind::AllowAlways,
                    domain::PermissionOptionKind::RejectOnce => PermissionOptionKind::RejectOnce,
                    domain::PermissionOptionKind::RejectAlways => {
                        PermissionOptionKind::RejectAlways
                    }
                },
            })
            .collect(),
        status: match request.status() {
            domain::PermissionStatus::Pending => PermissionStatus::Pending,
            domain::PermissionStatus::Answered { option_id, by } => PermissionStatus::Answered {
                option_id: option_id.clone(),
                by: match by {
                    domain::Answerer::Policy => Answerer::Policy,
                    domain::Answerer::Coordinator => Answerer::Coordinator,
                    domain::Answerer::User => Answerer::User,
                },
            },
            domain::PermissionStatus::Cancelled => PermissionStatus::Cancelled,
        },
        created_at: unix_millis(request.created_at()),
    }
}

fn agent_event(event: &domain::AgentEvent) -> AgentEvent {
    AgentEvent {
        agent_id: wire::AgentId::new(event.agent_id.to_string()),
        seq: event.seq,
        at: unix_millis(event.at),
        kind: agent_event_kind(&event.kind),
    }
}

fn agent_event_kind(kind: &domain::AgentEventKind) -> AgentEventKind {
    match kind {
        domain::AgentEventKind::Started => AgentEventKind::Started,
        domain::AgentEventKind::AssistantText { text } => {
            AgentEventKind::AssistantText { text: text.clone() }
        }
        domain::AgentEventKind::Thought { text } => AgentEventKind::Thought { text: text.clone() },
        domain::AgentEventKind::ToolCall {
            call_id,
            title,
            tool_kind,
        } => AgentEventKind::ToolCall {
            call_id: call_id.clone(),
            title: title.clone(),
            tool_kind: tool_kind_wire(*tool_kind),
        },
        domain::AgentEventKind::ToolResult {
            call_id,
            status,
            output,
        } => AgentEventKind::ToolResult {
            call_id: call_id.clone(),
            status: tool_call_status(*status),
            output: output.clone(),
        },
        domain::AgentEventKind::Plan { entries } => AgentEventKind::Plan {
            entries: entries
                .iter()
                .map(|entry| PlanEntry {
                    content: entry.content.clone(),
                    status: match entry.status {
                        domain::PlanEntryStatus::Pending => PlanEntryStatus::Pending,
                        domain::PlanEntryStatus::InProgress => PlanEntryStatus::InProgress,
                        domain::PlanEntryStatus::Completed => PlanEntryStatus::Completed,
                    },
                })
                .collect(),
        },
        domain::AgentEventKind::PermissionRequested { request_id } => {
            AgentEventKind::PermissionRequested {
                request_id: wire::PermissionRequestId::new(request_id.to_string()),
            }
        }
        domain::AgentEventKind::Usage { usage } => AgentEventKind::Usage {
            usage: token_usage(*usage),
        },
        domain::AgentEventKind::TurnFinished { stop_reason } => AgentEventKind::TurnFinished {
            stop_reason: match stop_reason {
                domain::StopReason::EndTurn => StopReason::EndTurn,
                domain::StopReason::MaxTokens => StopReason::MaxTokens,
                domain::StopReason::MaxTurnRequests => StopReason::MaxTurnRequests,
                domain::StopReason::Refusal => StopReason::Refusal,
                domain::StopReason::Cancelled => StopReason::Cancelled,
            },
        },
        domain::AgentEventKind::Error { message } => AgentEventKind::Error {
            message: message.clone(),
        },
        domain::AgentEventKind::Exited { exit_code } => AgentEventKind::Exited {
            exit_code: *exit_code,
        },
    }
}

fn tool_kind_wire(kind: domain::ToolKind) -> ToolKind {
    match kind {
        domain::ToolKind::Read => ToolKind::Read,
        domain::ToolKind::Edit => ToolKind::Edit,
        domain::ToolKind::Delete => ToolKind::Delete,
        domain::ToolKind::Move => ToolKind::Move,
        domain::ToolKind::Search => ToolKind::Search,
        domain::ToolKind::Execute => ToolKind::Execute,
        domain::ToolKind::Think => ToolKind::Think,
        domain::ToolKind::Fetch => ToolKind::Fetch,
        domain::ToolKind::Other => ToolKind::Other,
    }
}

fn tool_call_status(status: domain::ToolCallStatus) -> ToolCallStatus {
    match status {
        domain::ToolCallStatus::Pending => ToolCallStatus::Pending,
        domain::ToolCallStatus::InProgress => ToolCallStatus::InProgress,
        domain::ToolCallStatus::Completed => ToolCallStatus::Completed,
        domain::ToolCallStatus::Failed => ToolCallStatus::Failed,
    }
}

fn unix_millis(at: OffsetDateTime) -> UnixMillis {
    let millis = at.unix_timestamp().saturating_mul(1000) + i64::from(at.nanosecond() / 1_000_000);
    UnixMillis(millis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use as_domain::{ProjectId, ProjectName, Repo, RepoId, RepoName};
    use std::path::PathBuf;
    use uuid::Uuid;

    #[test]
    fn project_maps_repos_with_lossy_paths() {
        let project_id = ProjectId::from_uuid(Uuid::from_u128(10));
        let mut domain_project = domain::Project::new(
            project_id,
            ProjectName::new("Demo").unwrap(),
            OffsetDateTime::UNIX_EPOCH,
        );
        let repo = Repo::new(
            RepoId::from_uuid(Uuid::from_u128(1)),
            project_id,
            RepoName::new("main").unwrap(),
            PathBuf::from("/tmp/demo"),
            "main".into(),
            None,
            Vec::new(),
        )
        .unwrap();
        domain_project.set_repos(vec![repo]).unwrap();

        let wire = project(&domain_project);
        assert_eq!(wire.name, "Demo");
        assert_eq!(wire.repos.len(), 1);
        assert_eq!(wire.repos[0].name, "main");
        assert_eq!(wire.repos[0].path, "/tmp/demo");
        assert_eq!(wire.repos[0].default_branch, "main");
        assert_eq!(
            wire.repos[0].id.as_str(),
            domain_project.repos()[0].id().to_string()
        );
    }
}

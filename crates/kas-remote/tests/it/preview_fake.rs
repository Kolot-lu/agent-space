//! What the scripted daemon answers to the commands the ssh forwarder uses to list servers.

use kas_protocol::{
    Agent, AgentId, AgentKind, AgentStatus, BindScopeDto, Command, CommandOutput, IsolationMode,
    ModelChoice, PermissionMode, PreviewServerDto, Project, ProjectIcon, ProjectId, ServerKindDto,
    ServerStateDto, TokenUsage, UnixMillis,
};

/// An `Up` frontend.
pub(crate) const FRONTEND: u16 = 5173;
/// An `Up` database.
pub(crate) const DATABASE: u16 = 5432;
/// A server that has stopped.
pub(crate) const STOPPED: u16 = 5000;
/// An `Up` server on a privileged port.
pub(crate) const PRIVILEGED: u16 = 80;

pub(crate) fn answer(command: &Command) -> Option<CommandOutput> {
    match command {
        Command::ListProjects => Some(CommandOutput::Projects {
            projects: vec![project()],
        }),
        Command::ListAgents { .. } => Some(CommandOutput::Agents {
            agents: vec![agent()],
        }),
        Command::ListPreviewServers { .. } => Some(CommandOutput::PreviewServers {
            servers: vec![
                server(FRONTEND, ServerKindDto::Frontend, ServerStateDto::Up),
                server(DATABASE, ServerKindDto::Database, ServerStateDto::Up),
                server(STOPPED, ServerKindDto::Backend, ServerStateDto::Stopped),
                server(PRIVILEGED, ServerKindDto::Other, ServerStateDto::Up),
            ],
        }),
        _ => None,
    }
}

fn project() -> Project {
    Project {
        id: ProjectId::new("p1"),
        name: "demo".into(),
        created_at: UnixMillis(0),
        root: "/demo".into(),
        description: None,
        icon: ProjectIcon::Monogram,
        isolation: IsolationMode::InPlace,
        coordinator_can_edit_identity: false,
        repos: Vec::new(),
        storage_path: None,
        moved: None,
    }
}

fn agent() -> Agent {
    Agent {
        id: AgentId::new("a1"),
        project_id: ProjectId::new("p1"),
        name: "worker".into(),
        role: "worker".into(),
        kind: AgentKind::Worker,
        model: ModelChoice {
            provider: "fake".into(),
            model: "fake".into(),
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        status: AgentStatus::Idle,
        session_id: None,
        workspace: None,
        token_usage: TokenUsage {
            input: 0,
            output: 0,
            cache_read: 0,
            cache_write: 0,
        },
        removed_at: None,
        context_usage: None,
    }
}

fn server(port: u16, kind: ServerKindDto, state: ServerStateDto) -> PreviewServerDto {
    PreviewServerDto {
        agent: AgentId::new("a1"),
        port,
        bind: BindScopeDto::Loopback,
        kind,
        label: "server".into(),
        command: "serve".into(),
        pid: 1,
        state,
        shared: false,
        since: UnixMillis(0),
        last_seen: UnixMillis(0),
    }
}

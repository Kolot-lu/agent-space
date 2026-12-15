//! Exact JSON shapes for the UI wire protocol.

#![allow(clippy::unwrap_used)]

use kas_protocol::{
    Agent, AgentId, AgentKind, AgentStatus, ApiError, ClientMessage, Command, CommandOutput,
    ErrorCode, Event, IsolationMode, ModelChoice, Outcome, PermissionMode, Project, ProjectIcon,
    ProjectId, ProjectRepo, RepoId, RequestId, ServerMessage, TokenUsage, UnixMillis,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

fn assert_wire<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(
    value: &T,
    expected: serde_json::Value,
) {
    assert_eq!(serde_json::to_value(value).unwrap(), expected);
    let back: T = serde_json::from_value(expected).unwrap();
    assert_eq!(&back, value);
}

#[test]
fn hello_shape() {
    let msg = ClientMessage::Hello {
        protocol_version: 1,
        token: "secret".into(),
        client: "kas-ui/0.0.0".into(),
    };
    assert_wire(
        &msg,
        json!({
            "type": "hello",
            "protocol_version": 1,
            "token": "secret",
            "client": "kas-ui/0.0.0"
        }),
    );
}

#[test]
fn welcome_includes_optional_build_id() {
    let with_id = ServerMessage::Welcome {
        protocol_version: 1,
        daemon_version: "0.0.0".into(),
        build_id: Some("abc123-dirty".into()),
    };
    assert_wire(
        &with_id,
        json!({
            "type": "welcome",
            "protocol_version": 1,
            "daemon_version": "0.0.0",
            "build_id": "abc123-dirty"
        }),
    );
    let legacy = json!({
        "type": "welcome",
        "protocol_version": 1,
        "daemon_version": "0.0.0"
    });
    let back: ServerMessage = serde_json::from_value(legacy).unwrap();
    match back {
        ServerMessage::Welcome { build_id: None, .. } => {}
        other => panic!("expected missing build_id, got {other:?}"),
    }
}

#[test]
fn shutdown_command_shape() {
    let msg = ClientMessage::Request {
        id: RequestId(1),
        command: Command::Shutdown,
    };
    assert_wire(
        &msg,
        json!({
            "type": "request",
            "id": 1,
            "command": { "type": "shutdown" }
        }),
    );
}

#[test]
fn request_list_projects_shape() {
    let msg = ClientMessage::Request {
        id: RequestId(1),
        command: Command::ListProjects,
    };
    assert_wire(
        &msg,
        json!({
            "type": "request",
            "id": 1,
            "command": { "type": "list_projects" }
        }),
    );
}

#[test]
fn response_success_shape() {
    let msg = ServerMessage::Response {
        id: RequestId(1),
        outcome: Outcome::Success {
            output: CommandOutput::Done,
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "response",
            "id": 1,
            "outcome": {
                "status": "success",
                "output": { "type": "done" }
            }
        }),
    );
}

#[test]
fn response_failure_shape() {
    let msg = ServerMessage::Response {
        id: RequestId(2),
        outcome: Outcome::Failure {
            error: ApiError {
                code: ErrorCode::NotFound,
                message: "missing".into(),
            },
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "response",
            "id": 2,
            "outcome": {
                "status": "failure",
                "error": {
                    "code": "not_found",
                    "message": "missing"
                }
            }
        }),
    );
}

#[test]
fn event_agent_status_shape() {
    let agent = Agent {
        id: AgentId::new("a1"),
        project_id: ProjectId::new("p1"),
        name: "worker".into(),
        role: "core".into(),
        kind: AgentKind::Worker,
        model: ModelChoice {
            provider: "claude".into(),
            model: "opus".into(),
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        status: AgentStatus::WaitingLimit {
            provider: "claude".into(),
            resets_at: None,
        },
        session_id: None,
        workspace: None,
        token_usage: TokenUsage::default(),
    };
    let msg = ServerMessage::Event {
        event: Event::AgentSaved { agent },
    };
    assert_wire(
        &msg,
        json!({
            "type": "event",
            "event": {
                "type": "agent_saved",
                "agent": {
                    "id": "a1",
                    "project_id": "p1",
                    "name": "worker",
                    "role": "core",
                    "kind": "worker",
                    "model": {
                        "provider": "claude",
                        "model": "opus"
                    },
                    "permission_mode": "manual",
                    "status": {
                        "type": "waiting_limit",
                        "provider": "claude"
                    },
                    "token_usage": {
                        "input": 0,
                        "output": 0,
                        "cache_read": 0,
                        "cache_write": 0
                    }
                }
            }
        }),
    );
}

#[test]
fn ids_and_times_are_plain_json() {
    let id = ProjectId::new("019a1234-5678-7abc-8def-0123456789ab");
    assert_eq!(
        serde_json::to_value(&id).unwrap(),
        json!("019a1234-5678-7abc-8def-0123456789ab")
    );
    let at = UnixMillis(1_700_000_000_000);
    assert_eq!(
        serde_json::to_value(at).unwrap(),
        json!(1_700_000_000_000_i64)
    );
}

#[test]
fn project_includes_repos() {
    let project = Project {
        id: ProjectId::new("p1"),
        name: "Demo".into(),
        created_at: UnixMillis(1_700_000_000_000),
        root: "/tmp/demo".into(),
        description: None,
        icon: ProjectIcon::Monogram,
        isolation: IsolationMode::InPlace,
        coordinator_can_edit_identity: true,
        repos: vec![ProjectRepo {
            id: RepoId::new("r1"),
            name: "main".into(),
            path: "/tmp/demo".into(),
            default_branch: "main".into(),
        }],
    };
    assert_wire(
        &project,
        json!({
            "id": "p1",
            "name": "Demo",
            "created_at": 1_700_000_000_000_i64,
            "root": "/tmp/demo",
            "icon": { "kind": "monogram" },
            "isolation": "in_place",
            "coordinator_can_edit_identity": true,
            "repos": [{
                "id": "r1",
                "name": "main",
                "path": "/tmp/demo",
                "default_branch": "main"
            }]
        }),
    );
}

#[test]
fn unknown_command_is_rejected() {
    let raw = json!({
        "type": "request",
        "id": 1,
        "command": { "type": "nope" }
    });
    assert!(serde_json::from_value::<ClientMessage>(raw).is_err());
}

//! Exact JSON shapes for the UI wire protocol.

#![allow(clippy::unwrap_used)]

use kas_protocol::{
    Agent, AgentId, AgentKind, AgentStatus, ApiError, ClientMessage, Command, CommandClass,
    CommandId, CommandLimits, CommandOrigin, CommandOutput, CommandRun, CommandStatus, ErrorCode,
    Event, IsolationMode, LimitState, MemoryPolicy, ModelChoice, Outcome, PermissionMode, Project,
    ProjectIcon, ProjectId, ProjectRepo, QueueReason, RepoId, RequestId, ServerMessage, SystemLoad,
    SystemLoadSnapshot, TokenUsage, UnixMillis, WaitMode,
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

#[test]
fn list_commands_and_get_load_shapes() {
    let list = ClientMessage::Request {
        id: RequestId(3),
        command: Command::ListCommands {
            project: Some(ProjectId::new("p1")),
            agent: None,
            include_finished: true,
        },
    };
    assert_wire(
        &list,
        json!({
            "type": "request",
            "id": 3,
            "command": {
                "type": "list_commands",
                "project": "p1",
                "include_finished": true
            }
        }),
    );
    let load = ClientMessage::Request {
        id: RequestId(4),
        command: Command::GetSystemLoad,
    };
    assert_wire(
        &load,
        json!({
            "type": "request",
            "id": 4,
            "command": { "type": "get_system_load" }
        }),
    );
}

#[test]
fn command_run_output_and_event_shapes() {
    let run = sample_command_run();
    let response = ServerMessage::Response {
        id: RequestId(5),
        outcome: Outcome::Success {
            output: CommandOutput::CommandRun { run: run.clone() },
        },
    };
    assert_wire(
        &response,
        json!({
            "type": "response",
            "id": 5,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "command_run",
                    "run": sample_command_run_json()
                }
            }
        }),
    );
    let event = ServerMessage::Event {
        event: Event::CommandSaved { run },
    };
    assert_wire(
        &event,
        json!({
            "type": "event",
            "event": {
                "type": "command_saved",
                "run": sample_command_run_json()
            }
        }),
    );
}

#[test]
fn panic_command_and_output_shapes() {
    let agent = "00000000-0000-0000-0000-0000000000aa";
    let project = "00000000-0000-0000-0000-0000000000bb";
    for (id, command, tag) in [
        (7u32, Command::GetPanicPreview, "get_panic_preview"),
        (8, Command::Panic, "panic"),
    ] {
        assert_wire(
            &ClientMessage::Request {
                id: RequestId(id),
                command,
            },
            json!({"type": "request", "id": id, "command": {"type": tag}}),
        );
    }
    assert_wire(
        &ServerMessage::Response {
            id: RequestId(9),
            outcome: Outcome::Success {
                output: CommandOutput::PanicPreview {
                    running_commands: 2,
                    queued_commands: 1,
                    agents: vec![AgentId::new(agent)],
                    projects: vec![ProjectId::new(project)],
                },
            },
        },
        json!({
            "type": "response", "id": 9,
            "outcome": {"status": "success", "output": {
                "type": "panic_preview", "running_commands": 2, "queued_commands": 1,
                "agents": [agent], "projects": [project]
            }}
        }),
    );
    assert_wire(
        &ServerMessage::Response {
            id: RequestId(10),
            outcome: Outcome::Success {
                output: CommandOutput::PanicReport {
                    killed_commands: 2,
                    cancelled_commands: 1,
                    paused_agents: vec![AgentId::new(agent)],
                    projects: vec![ProjectId::new(project)],
                    failures: vec!["worker: pause failed: boom".into()],
                },
            },
        },
        json!({
            "type": "response", "id": 10,
            "outcome": {"status": "success", "output": {
                "type": "panic_report", "killed_commands": 2, "cancelled_commands": 1,
                "paused_agents": [agent], "projects": [project],
                "failures": ["worker: pause failed: boom"]
            }}
        }),
    );
}

#[test]
fn system_load_snapshot_output_shape() {
    let msg = ServerMessage::Response {
        id: RequestId(6),
        outcome: Outcome::Success {
            output: CommandOutput::SystemLoad {
                snapshot: SystemLoadSnapshot {
                    load: SystemLoad {
                        ram_used_percent: 55,
                        ram_total_bytes: 64,
                        ram_available_bytes: 22,
                        swap_used_percent: 3,
                        cpu_percent: 71,
                        sampled_at: UnixMillis(1_715_000_000_000),
                    },
                    running_heavy: 2,
                    limits: CommandLimits {
                        heavy_cap: 3,
                        min_ram_available_percent: 20,
                        max_cpu_percent: 85,
                        act_ram_percent: 95,
                        memory_policy: MemoryPolicy::Ask,
                    },
                    queued: 4,
                },
            },
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "response",
            "id": 6,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "system_load",
                    "snapshot": {
                        "load": {
                            "ram_used_percent": 55,
                            "ram_total_bytes": 64,
                            "ram_available_bytes": 22,
                            "swap_used_percent": 3,
                            "cpu_percent": 71,
                            "sampled_at": 1_715_000_000_000_i64
                        },
                        "running_heavy": 2,
                        "limits": {
                            "heavy_cap": 3,
                            "min_ram_available_percent": 20,
                            "max_cpu_percent": 85,
                            "act_ram_percent": 95,
                            "memory_policy": "ask"
                        },
                        "queued": 4
                    }
                }
            }
        }),
    );
}

#[test]
fn list_limits_and_resume_agent_now_shapes() {
    let list = ClientMessage::Request {
        id: RequestId(7),
        command: Command::ListLimits,
    };
    assert_wire(
        &list,
        json!({
            "type": "request",
            "id": 7,
            "command": { "type": "list_limits" }
        }),
    );
    let resume = ClientMessage::Request {
        id: RequestId(8),
        command: Command::ResumeAgentNow {
            agent: AgentId::new("a1"),
        },
    };
    assert_wire(
        &resume,
        json!({
            "type": "request",
            "id": 8,
            "command": { "type": "resume_agent_now", "agent": "a1" }
        }),
    );
}

#[test]
fn limit_state_and_limits_output_shapes() {
    let state = sample_limit_state(
        "weekly",
        Some(UnixMillis(1_700_000_000_000)),
        UnixMillis(1_700_000_030_000),
        &["a1"],
    );
    assert_wire(
        &state,
        json!({
            "provider": "claude",
            "provider_name": "Claude",
            "kind": "weekly",
            "resets_at": 1_700_000_000_000_i64,
            "next_check_at": 1_700_000_030_000_i64,
            "agents": ["a1"]
        }),
    );
    let listed = sample_limit_state(
        "unknown",
        None,
        UnixMillis(1_700_000_300_000),
        &["a1", "a2"],
    );
    let msg = ServerMessage::Response {
        id: RequestId(9),
        outcome: Outcome::Success {
            output: CommandOutput::Limits {
                limits: vec![listed],
            },
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "response",
            "id": 9,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "limits",
                    "limits": [{
                        "provider": "claude",
                        "provider_name": "Claude",
                        "kind": "unknown",
                        "next_check_at": 1_700_000_300_000_i64,
                        "agents": ["a1", "a2"]
                    }]
                }
            }
        }),
    );
}

fn sample_limit_state(
    kind: &str,
    resets_at: Option<UnixMillis>,
    next_check_at: UnixMillis,
    agents: &[&str],
) -> LimitState {
    LimitState {
        provider: "claude".into(),
        provider_name: "Claude".into(),
        kind: kind.into(),
        resets_at,
        next_check_at,
        agents: agents.iter().map(|id| AgentId::new(*id)).collect(),
    }
}

fn sample_cwd() -> String {
    std::env::temp_dir()
        .join("kas-wire-demo")
        .to_string_lossy()
        .into_owned()
}

fn sample_command_run() -> CommandRun {
    CommandRun {
        id: CommandId::new("c1"),
        project: ProjectId::new("p1"),
        agent: Some(AgentId::new("a1")),
        origin: CommandOrigin::RunCommand,
        argv: vec!["cargo".into(), "test".into()],
        cwd: sample_cwd(),
        class: CommandClass::Test,
        wait: WaitMode::Notify,
        status: CommandStatus::Queued {
            position: 1,
            reason: QueueReason::HeavyCap { running: 2, cap: 2 },
        },
        progress: None,
        queued_at: UnixMillis(1_700_000_000_000),
        started_at: None,
        finished_at: None,
        peak_rss_bytes: None,
    }
}

fn sample_command_run_json() -> serde_json::Value {
    json!({
        "id": "c1",
        "project": "p1",
        "agent": "a1",
        "origin": "run_command",
        "argv": ["cargo", "test"],
        "cwd": sample_cwd(),
        "class": "test",
        "wait": "notify",
        "status": {
            "type": "queued",
            "position": 1,
            "reason": { "type": "heavy_cap", "running": 2, "cap": 2 }
        },
        "queued_at": 1_700_000_000_000_i64
    })
}

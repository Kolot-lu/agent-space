//! Wire-format tests: commands.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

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
    let roles = ClientMessage::Request {
        id: RequestId(5),
        command: Command::SetRepoRoles {
            project: ProjectId::new("p1"),
            repo: RepoId::new("r1"),
            roles: vec!["core".into()],
        },
    };
    assert_wire(
        &roles,
        json!({
            "type": "request",
            "id": 5,
            "command": {
                "type": "set_repo_roles",
                "project": "p1",
                "repo": "r1",
                "roles": ["core"]
            }
        }),
    );
    let primary = ClientMessage::Request {
        id: RequestId(6),
        command: Command::SetPrimaryRepo {
            project: ProjectId::new("p1"),
            repo: RepoId::new("r1"),
        },
    };
    assert_wire(
        &primary,
        json!({
            "type": "request",
            "id": 6,
            "command": {
                "type": "set_primary_repo",
                "project": "p1",
                "repo": "r1"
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
fn queue_reason_disk_round_trip() {
    assert_wire(
        &QueueReason::Disk { free_percent: 4 },
        json!({ "type": "disk", "free_percent": 4 }),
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
                    running_light: None,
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
fn command_run_context_round_trips_and_an_old_run_still_reads() {
    let mut run = sample_command_run();
    run.task = Some(TaskId::new("t1"));
    run.agent_name = Some("core-2".into());
    run.description = Some("Full check of the Providers page".into());
    let mut expected = sample_command_run_json();
    expected["task"] = json!("t1");
    expected["agent_name"] = json!("core-2");
    expected["description"] = json!("Full check of the Providers page");
    assert_wire(&run, expected);

    // A run saved or sent without the new keys reads with them empty.
    let old: CommandRun = serde_json::from_value(sample_command_run_json()).unwrap();
    assert_eq!(old.task, None);
    assert_eq!(old.agent_name, None);
    assert_eq!(old.description, None);
}

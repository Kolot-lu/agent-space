//! Wire-format tests: autonomy commands and events.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn get_autonomy_command_shape() {
    let msg = ClientMessage::Request {
        id: RequestId(11),
        command: Command::GetAutonomy {
            project: ProjectId::new("p1"),
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "request",
            "id": 11,
            "command": { "type": "get_autonomy", "project": "p1" }
        }),
    );
}

#[test]
fn set_autonomy_policy_command_shape() {
    let msg = ClientMessage::Request {
        id: RequestId(12),
        command: Command::SetAutonomyPolicy {
            project: ProjectId::new("p1"),
            policy: AutonomyPolicy {
                mode: AutonomyMode::Semi,
                max_consecutive_failures: 3,
                budget: Budget {
                    max_tokens: Some(1_000),
                    max_minutes: None,
                },
            },
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "request",
            "id": 12,
            "command": {
                "type": "set_autonomy_policy",
                "project": "p1",
                "policy": {
                    "mode": "semi",
                    "max_consecutive_failures": 3,
                    "budget": { "max_tokens": 1000 }
                }
            }
        }),
    );
}

#[test]
fn pause_and_resume_autonomy_command_shapes() {
    let pause = ClientMessage::Request {
        id: RequestId(13),
        command: Command::PauseAutonomy {
            project: ProjectId::new("p1"),
        },
    };
    assert_wire(
        &pause,
        json!({
            "type": "request",
            "id": 13,
            "command": { "type": "pause_autonomy", "project": "p1" }
        }),
    );
    let resume = ClientMessage::Request {
        id: RequestId(14),
        command: Command::ResumeAutonomy {
            project: ProjectId::new("p1"),
        },
    };
    assert_wire(
        &resume,
        json!({
            "type": "request",
            "id": 14,
            "command": { "type": "resume_autonomy", "project": "p1" }
        }),
    );
}

#[test]
fn autonomy_output_and_event_shapes() {
    let output = CommandOutput::Autonomy {
        policy: AutonomyPolicy {
            mode: AutonomyMode::Manual,
            max_consecutive_failures: 3,
            budget: Budget {
                max_tokens: None,
                max_minutes: None,
            },
        },
        state: AutonomyState::Running {
            since: UnixMillis(0),
        },
        tokens_used: 0,
        minutes_used: 0,
    };
    assert_wire(
        &output,
        json!({
            "type": "autonomy",
            "policy": {
                "mode": "manual",
                "max_consecutive_failures": 3,
                "budget": {}
            },
            "state": { "kind": "running", "since": 0 },
            "tokens_used": 0,
            "minutes_used": 0
        }),
    );
    let event = ServerMessage::Event {
        event: Event::AutonomyChanged {
            project: ProjectId::new("p1"),
        },
    };
    assert_wire(
        &event,
        json!({
            "type": "event",
            "event": { "type": "autonomy_changed", "project": "p1" }
        }),
    );
}

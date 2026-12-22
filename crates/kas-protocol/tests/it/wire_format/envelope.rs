//! Wire-format tests: envelope.

#![allow(clippy::unwrap_used)]

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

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
        permission: None,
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
fn unknown_command_is_rejected() {
    let raw = json!({
        "type": "request",
        "id": 1,
        "command": { "type": "nope" }
    });
    assert!(serde_json::from_value::<ClientMessage>(raw).is_err());
}

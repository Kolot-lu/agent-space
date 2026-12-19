//! Wire-format tests: attachments.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn attachment_commands_and_outputs_round_trip() {
    let add = ClientMessage::Request {
        id: RequestId(11),
        command: Command::AddAttachment {
            project: ProjectId::new("p1"),
            name: "shot.png".into(),
            mime: Some("image/png".into()),
            data_base64: SensitiveString::new("AAAA"),
        },
    };
    assert_wire(
        &add,
        json!({
            "type": "request",
            "id": 11,
            "command": {
                "type": "add_attachment",
                "project": "p1",
                "name": "shot.png",
                "mime": "image/png",
                "data_base64": "AAAA"
            }
        }),
    );
    let from_path = ClientMessage::Request {
        id: RequestId(12),
        command: Command::AddAttachmentFromPath {
            project: ProjectId::new("p1"),
            path: "shot.png".into(),
        },
    };
    assert_wire(
        &from_path,
        json!({
            "type": "request",
            "id": 12,
            "command": {
                "type": "add_attachment_from_path",
                "project": "p1",
                "path": "shot.png"
            }
        }),
    );
    let get_ids = ClientMessage::Request {
        id: RequestId(13),
        command: Command::GetAttachments {
            ids: vec![AttachmentId::new("a1")],
        },
    };
    assert_wire(
        &get_ids,
        json!({
            "type": "request",
            "id": 13,
            "command": { "type": "get_attachments", "ids": ["a1"] }
        }),
    );
    let get_content = ClientMessage::Request {
        id: RequestId(14),
        command: Command::GetAttachmentContent {
            id: AttachmentId::new("a1"),
        },
    };
    assert_wire(
        &get_content,
        json!({
            "type": "request",
            "id": 14,
            "command": { "type": "get_attachment_content", "id": "a1" }
        }),
    );
}

fn sample_attachment() -> AttachmentDto {
    AttachmentDto {
        id: AttachmentId::new("a1"),
        name: "shot.png".into(),
        mime: "image/png".into(),
        kind: AttachmentKind::Image,
        size: 4,
        created_at: UnixMillis(1_700_000_000_000),
    }
}

fn sample_attachment_json() -> serde_json::Value {
    json!({
        "id": "a1",
        "name": "shot.png",
        "mime": "image/png",
        "kind": "image",
        "size": 4,
        "created_at": 1_700_000_000_000_i64
    })
}

#[test]
fn attachment_dto_and_output_shapes() {
    let attachment = sample_attachment();
    assert_wire(&attachment, sample_attachment_json());
    let stored = ServerMessage::Response {
        id: RequestId(15),
        outcome: Outcome::Success {
            output: CommandOutput::Attachment {
                attachment: attachment.clone(),
            },
        },
    };
    assert_wire(
        &stored,
        json!({
            "type": "response",
            "id": 15,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "attachment",
                    "attachment": sample_attachment_json()
                }
            }
        }),
    );
    let listed = ServerMessage::Response {
        id: RequestId(16),
        outcome: Outcome::Success {
            output: CommandOutput::Attachments {
                attachments: vec![attachment],
            },
        },
    };
    assert_wire(
        &listed,
        json!({
            "type": "response",
            "id": 16,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "attachments",
                    "attachments": [sample_attachment_json()]
                }
            }
        }),
    );
}

#[test]
fn attachment_content_and_legacy_defaults() {
    let bytes = ServerMessage::Response {
        id: RequestId(17),
        outcome: Outcome::Success {
            output: CommandOutput::AttachmentContent {
                mime: "image/png".into(),
                data_base64: "AAAA".into(),
            },
        },
    };
    assert_wire(
        &bytes,
        json!({
            "type": "response",
            "id": 17,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "attachment_content",
                    "mime": "image/png",
                    "data_base64": "AAAA"
                }
            }
        }),
    );
    let decoded: Command = serde_json::from_value(json!({
        "type": "send_input",
        "agent": "a1",
        "text": "hi"
    }))
    .expect("legacy send_input");
    assert_eq!(
        decoded,
        Command::SendInput {
            agent: AgentId::new("a1"),
            text: "hi".into(),
            attachments: Vec::new(),
        }
    );
    let event: AgentEventKind = serde_json::from_value(json!({
        "type": "user_message",
        "text": "hello"
    }))
    .expect("legacy user_message");
    assert_eq!(
        event,
        AgentEventKind::UserMessage {
            text: "hello".into(),
            attachments: Vec::new(),
        }
    );
}

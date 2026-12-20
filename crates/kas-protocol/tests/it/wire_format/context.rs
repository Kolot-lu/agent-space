//! Round-trip checks for task-context commands and every pack source variant.

use super::helpers::assert_wire;
use kas_protocol::{
    AgentId, ClientMessage, Command, CommandOutput, MemoryRecordId, MessageId, Outcome,
    PackItemView, PackSectionKind, PackSectionView, PackSourceView, ProjectId, RequestId,
    ServerMessage, TaskContextKind, TaskContextView, TaskId, UnixMillis,
};
use serde_json::json;

const PROJECT: &str = "00000000-0000-0000-0000-000000000001";
const TASK: &str = "00000000-0000-0000-0000-000000000002";
const AGENT: &str = "00000000-0000-0000-0000-000000000003";
const RECORD: &str = "00000000-0000-0000-0000-000000000004";
const MESSAGE: &str = "00000000-0000-0000-0000-000000000005";

#[test]
fn get_task_context_command_round_trip() {
    let request = ClientMessage::Request {
        id: RequestId(1),
        command: Command::GetTaskContext {
            project_id: ProjectId::new(PROJECT),
            task_id: TaskId::new(TASK),
            live: false,
        },
    };
    assert_wire(
        &request,
        json!({
            "type": "request",
            "id": 1,
            "command": {
                "type": "get_task_context",
                "project_id": PROJECT,
                "task_id": TASK,
                "live": false
            }
        }),
    );
}

#[test]
fn task_context_output_round_trips_every_pack_source() {
    let view = TaskContextView {
        kind: TaskContextKind::AtStart,
        agent_id: Some(AgentId::new(AGENT)),
        delivered_at: Some(UnixMillis(1_700_000_000_000)),
        budget: 4000,
        tokens: 5,
        sections: vec![PackSectionView {
            kind: PackSectionKind::Task,
            tokens: 5,
            dropped: 1,
            items: vec![
                item(PackSourceView::Task {
                    id: TaskId::new(TASK),
                }),
                item(PackSourceView::Record {
                    id: MemoryRecordId::new(RECORD),
                }),
                item(PackSourceView::Summary {
                    path: "crates/app".into(),
                }),
                item(PackSourceView::Symbol {
                    path: "src/lib.rs".into(),
                    qualified: "run".into(),
                }),
                item(PackSourceView::Message {
                    id: MessageId::new(MESSAGE),
                }),
            ],
        }],
        notes: vec!["keyword-only search".into()],
    };
    let response = ServerMessage::Response {
        id: RequestId(2),
        outcome: Outcome::Success {
            output: CommandOutput::TaskContext {
                context: Some(view),
            },
        },
    };
    assert_wire(
        &response,
        json!({
            "type": "response",
            "id": 2,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "task_context",
                    "context": {
                        "kind": "at_start",
                        "agent_id": AGENT,
                        "delivered_at": 1_700_000_000_000i64,
                        "budget": 4000,
                        "tokens": 5,
                        "sections": [{
                            "kind": "task",
                            "tokens": 5,
                            "dropped": 1,
                            "items": [
                                source_item(&json!({ "type": "task", "id": TASK })),
                                source_item(&json!({ "type": "record", "id": RECORD })),
                                source_item(&json!({ "type": "summary", "path": "crates/app" })),
                                source_item(&json!({
                                    "type": "symbol",
                                    "path": "src/lib.rs",
                                    "qualified": "run"
                                })),
                                source_item(&json!({ "type": "message", "id": MESSAGE })),
                            ]
                        }],
                        "notes": ["keyword-only search"]
                    }
                }
            }
        }),
    );
}

#[test]
fn task_context_none_round_trip() {
    let response = ServerMessage::Response {
        id: RequestId(3),
        outcome: Outcome::Success {
            output: CommandOutput::TaskContext { context: None },
        },
    };
    assert_wire(
        &response,
        json!({
            "type": "response",
            "id": 3,
            "outcome": {
                "status": "success",
                "output": { "type": "task_context", "context": null }
            }
        }),
    );
}

fn item(source: PackSourceView) -> PackItemView {
    PackItemView {
        text: "item".into(),
        tokens: 1,
        source,
    }
}

fn source_item(source: &serde_json::Value) -> serde_json::Value {
    json!({ "text": "item", "tokens": 1, "source": source })
}

//! Wire-format tests: overlap command, output and event.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn get_overlaps_command_and_output_shapes() {
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(21),
            command: Command::GetOverlaps {
                project_id: ProjectId::new("p1"),
            },
        },
        json!({
            "type": "request",
            "id": 21,
            "command": { "type": "get_overlaps", "project_id": "p1" }
        }),
    );
    assert_wire(
        &CommandOutput::Overlaps {
            overlaps: vec![Overlap {
                task_a: TaskId::new("t1"),
                task_b: TaskId::new("t2"),
                paths: vec!["crates/a.rs".into()],
            }],
        },
        json!({
            "type": "overlaps",
            "overlaps": [{
                "task_a": "t1",
                "task_b": "t2",
                "paths": ["crates/a.rs"]
            }]
        }),
    );
}

#[test]
fn overlaps_changed_event_shape() {
    assert_wire(
        &ServerMessage::Event {
            event: Event::OverlapsChanged {
                project_id: ProjectId::new("p1"),
            },
        },
        json!({
            "type": "event",
            "event": { "type": "overlaps_changed", "project_id": "p1" }
        }),
    );
}

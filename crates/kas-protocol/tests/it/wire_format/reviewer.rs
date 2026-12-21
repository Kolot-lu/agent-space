//! Wire-format tests: reviewer policy and task reviews.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn reviewer_commands_and_event_shapes() {
    let msg = ClientMessage::Request {
        id: RequestId(31),
        command: Command::SetReviewerPolicy {
            project: ProjectId::new("p1"),
            enabled: true,
            choice: None,
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "request",
            "id": 31,
            "command": {
                "type": "set_reviewer_policy",
                "project": "p1",
                "enabled": true
            }
        }),
    );
    let event = ServerMessage::Event {
        event: Event::TaskReviewChanged {
            project: ProjectId::new("p1"),
            task: TaskId::new("t1"),
        },
    };
    assert_wire(
        &event,
        json!({
            "type": "event",
            "event": {
                "type": "task_review_changed",
                "project": "p1",
                "task": "t1"
            }
        }),
    );
}

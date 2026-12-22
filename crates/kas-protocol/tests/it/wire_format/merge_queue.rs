//! Wire-format tests: merge-queue commands, outputs and event.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn merge_queue_commands_round_trip() {
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(31),
            command: Command::GetMergeQueue {
                project: ProjectId::new("p1"),
            },
        },
        json!({
            "type": "request",
            "id": 31,
            "command": { "type": "get_merge_queue", "project": "p1" }
        }),
    );
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(32),
            command: Command::CancelMerge {
                task: TaskId::new("t1"),
            },
        },
        json!({
            "type": "request",
            "id": 32,
            "command": { "type": "cancel_merge", "task": "t1" }
        }),
    );
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(33),
            command: Command::RetryMerge {
                entry: MergeEntryId::new("e1"),
            },
        },
        json!({
            "type": "request",
            "id": 33,
            "command": { "type": "retry_merge", "entry": "e1" }
        }),
    );
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(34),
            command: Command::SetMergeChecks {
                project: ProjectId::new("p1"),
                repo: RepoId::new("r1"),
                checks: vec![MergeCheckDto {
                    name: "fmt".into(),
                    argv: vec!["cargo".into(), "fmt".into()],
                }],
            },
        },
        json!({
            "type": "request",
            "id": 34,
            "command": {
                "type": "set_merge_checks",
                "project": "p1",
                "repo": "r1",
                "checks": [{ "name": "fmt", "argv": ["cargo", "fmt"] }]
            }
        }),
    );
}

#[test]
fn merge_queue_outputs_and_event_shapes() {
    let entry = sample_entry();
    assert_wire(
        &CommandOutput::MergeQueue {
            entries: vec![entry.clone()],
        },
        json!({
            "type": "merge_queue",
            "entries": [sample_entry_json()]
        }),
    );
    assert_wire(
        &CommandOutput::MergeEntry {
            entry: entry.clone(),
        },
        json!({
            "type": "merge_entry",
            "entry": sample_entry_json()
        }),
    );
    assert_wire(
        &ServerMessage::Event {
            event: Event::MergeQueueChanged {
                project: ProjectId::new("p1"),
                entry,
            },
        },
        json!({
            "type": "event",
            "event": {
                "type": "merge_queue_changed",
                "project": "p1",
                "entry": sample_entry_json()
            }
        }),
    );
}

fn sample_entry() -> MergeEntryDto {
    MergeEntryDto {
        id: MergeEntryId::new("e1"),
        project: ProjectId::new("p1"),
        task: TaskId::new("t1"),
        repo: RepoId::new("r1"),
        repo_name: "app".into(),
        branch: "kas/p/w".into(),
        target: "main".into(),
        step: MergeStepDto::Checking {
            done: 1,
            total: 3,
            run: Some(CommandId::new("c1")),
        },
        attempts: 0,
        queued_at: UnixMillis(1),
        updated_at: UnixMillis(2),
    }
}

fn sample_entry_json() -> serde_json::Value {
    json!({
        "id": "e1",
        "project": "p1",
        "task": "t1",
        "repo": "r1",
        "repo_name": "app",
        "branch": "kas/p/w",
        "target": "main",
        "step": { "type": "checking", "done": 1, "total": 3, "run": "c1" },
        "attempts": 0,
        "queued_at": 1,
        "updated_at": 2
    })
}

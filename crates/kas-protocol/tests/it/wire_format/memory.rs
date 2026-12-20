//! Wire-format tests: memory search and record commands.

#![allow(clippy::unwrap_used)]

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

const PROJECT: &str = "00000000-0000-0000-0000-000000000001";
const RECORD: &str = "00000000-0000-0000-0000-000000000002";

#[test]
fn search_and_get_memory_commands_round_trip() {
    assert_wire(
        &request(
            3,
            Command::SearchMemory {
                project_id: ProjectId::new(PROJECT),
                query: "lock".into(),
                kinds: vec![SearchKind::Fact, SearchKind::Plan],
                limit: Some(10),
            },
        ),
        json!({
            "type": "request",
            "id": 3,
            "command": {
                "type": "search_memory",
                "project_id": PROJECT,
                "query": "lock",
                "kinds": ["fact", "plan"],
                "limit": 10
            }
        }),
    );
    assert_wire(
        &request(
            4,
            Command::GetMemoryRecord {
                project_id: ProjectId::new(PROJECT),
                record_id: MemoryRecordId::new(RECORD),
            },
        ),
        json!({
            "type": "request",
            "id": 4,
            "command": {
                "type": "get_memory_record",
                "project_id": PROJECT,
                "record_id": RECORD
            }
        }),
    );
}

#[test]
fn remember_supersede_retire_memory_commands_round_trip() {
    assert_wire(
        &request(
            5,
            Command::RememberMemoryRecord {
                project_id: ProjectId::new(PROJECT),
                kind: MemoryKind::Fact,
                title: "Lock".into(),
                body: "holds a lock".into(),
                tags: vec!["core".into()],
            },
        ),
        json!({
            "type": "request",
            "id": 5,
            "command": {
                "type": "remember_memory_record",
                "project_id": PROJECT,
                "kind": "fact",
                "title": "Lock",
                "body": "holds a lock",
                "tags": ["core"]
            }
        }),
    );
    assert_wire(
        &request(
            6,
            Command::SupersedeMemoryRecord {
                project_id: ProjectId::new(PROJECT),
                record_id: MemoryRecordId::new(RECORD),
                body: "updated".into(),
            },
        ),
        json!({
            "type": "request",
            "id": 6,
            "command": {
                "type": "supersede_memory_record",
                "project_id": PROJECT,
                "record_id": RECORD,
                "body": "updated"
            }
        }),
    );
    assert_wire(
        &request(
            7,
            Command::RetireMemoryRecord {
                project_id: ProjectId::new(PROJECT),
                record_id: MemoryRecordId::new(RECORD),
            },
        ),
        json!({
            "type": "request",
            "id": 7,
            "command": {
                "type": "retire_memory_record",
                "project_id": PROJECT,
                "record_id": RECORD
            }
        }),
    );
}

#[test]
fn memory_search_and_record_outputs_round_trip() {
    let search = ServerMessage::Response {
        id: RequestId(3),
        outcome: Outcome::Success {
            output: CommandOutput::MemorySearch {
                results: MemorySearchView {
                    mode: SearchMode::KeywordOnly,
                    hits: vec![MemoryHit {
                        kind: SearchKind::Fact,
                        record_id: Some(MemoryRecordId::new(RECORD)),
                        title: "Lock".into(),
                        snippet: "holds a lock".into(),
                        path: Some("src/lib.rs".into()),
                        score: Some(0.5),
                        supersedes_title: Some("Old lock".into()),
                    }],
                    counts: vec![
                        KindCount {
                            kind: SearchKind::Fact,
                            count: 1,
                        },
                        KindCount {
                            kind: SearchKind::Plan,
                            count: 1,
                        },
                    ],
                },
            },
        },
    };
    assert_wire(
        &search,
        json!({
            "type": "response",
            "id": 3,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "memory_search",
                    "results": {
                        "mode": "keyword_only",
                        "hits": [{
                            "kind": "fact",
                            "record_id": RECORD,
                            "title": "Lock",
                            "snippet": "holds a lock",
                            "path": "src/lib.rs",
                            "score": 0.5,
                            "supersedes_title": "Old lock"
                        }],
                        "counts": [
                            { "kind": "fact", "count": 1 },
                            { "kind": "plan", "count": 1 }
                        ]
                    }
                }
            }
        }),
    );
    let record = ServerMessage::Response {
        id: RequestId(4),
        outcome: Outcome::Success {
            output: CommandOutput::MemoryRecord {
                record: sample_record(),
            },
        },
    };
    assert_wire(
        &record,
        json!({
            "type": "response",
            "id": 4,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "memory_record",
                    "record": sample_record_json()
                }
            }
        }),
    );
}

fn request(id: u32, command: Command) -> ClientMessage {
    ClientMessage::Request {
        id: RequestId(id),
        command,
    }
}

fn sample_record() -> MemoryRecordView {
    MemoryRecordView {
        id: MemoryRecordId::new(RECORD),
        kind: MemoryKind::Fact,
        title: "Lock".into(),
        body: "holds a lock".into(),
        tags: vec!["core".into()],
        status: RecordStatus::Active,
        author: Sender::User,
        created_at: UnixMillis(0),
        path: Some("src/lib.rs".into()),
        history: vec![RecordVersion {
            id: MemoryRecordId::new(RECORD),
            body: "holds a lock".into(),
            author: Sender::User,
            created_at: UnixMillis(0),
            status: RecordStatus::Active,
        }],
    }
}

fn sample_record_json() -> serde_json::Value {
    json!({
        "id": RECORD,
        "kind": "fact",
        "title": "Lock",
        "body": "holds a lock",
        "tags": ["core"],
        "status": "active",
        "author": { "type": "user" },
        "created_at": 0,
        "path": "src/lib.rs",
        "history": [{
            "id": RECORD,
            "body": "holds a lock",
            "author": { "type": "user" },
            "created_at": 0,
            "status": "active"
        }]
    })
}

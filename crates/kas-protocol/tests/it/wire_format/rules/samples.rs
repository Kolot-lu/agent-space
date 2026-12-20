//! Shared rule wire-format sample builders.

use kas_protocol::{
    ClientMessage, Command, CommandOutput, MemoryRecordId, Outcome, PlanNodeId, ProjectId,
    RecordStatus, RecordVersion, RequestId, RuleInput, RuleScope, RuleSource, RuleView, Sender,
    ServerMessage, UnixMillis,
};

use super::super::helpers::assert_wire;
use serde_json::{Value, json};

pub(super) const PROJECT: &str = "00000000-0000-0000-0000-000000000001";
pub(super) const RULE: &str = "00000000-0000-0000-0000-000000000021";
pub(super) const OTHER: &str = "00000000-0000-0000-0000-000000000022";
pub(super) const NODE: &str = "00000000-0000-0000-0000-000000000011";

pub(super) fn assert_cmd(id: u32, command: Command, command_json: &Value) {
    let request = ClientMessage::Request {
        id: RequestId(id),
        command,
    };
    let expected = json!({
        "type": "request",
        "id": id,
        "command": command_json
    });
    assert_wire(&request, expected);
}

pub(super) fn assert_out(id: u32, output: CommandOutput, output_json: &Value) {
    let response = ServerMessage::Response {
        id: RequestId(id),
        outcome: Outcome::Success { output },
    };
    let expected = json!({
        "type": "response",
        "id": id,
        "outcome": {
            "status": "success",
            "output": output_json
        }
    });
    assert_wire(&response, expected);
}

pub(super) fn pid() -> ProjectId {
    ProjectId::new(PROJECT)
}

pub(super) fn rid(id: &str) -> MemoryRecordId {
    MemoryRecordId::new(id)
}

pub(super) fn sample_input(scope: RuleScope) -> RuleInput {
    RuleInput {
        title: "Squash merges only".into(),
        body: "Use squash merges".into(),
        scope,
        tags: vec!["git".into()],
        reason: Some("agreed".into()),
    }
}

pub(super) fn input_json(scope: &Value) -> Value {
    json!({
        "title": "Squash merges only",
        "body": "Use squash merges",
        "scope": scope,
        "tags": ["git"],
        "reason": "agreed"
    })
}

pub(super) fn sample_view(scope: RuleScope) -> RuleView {
    RuleView {
        record_id: rid(RULE),
        title: "Squash merges only".into(),
        body: "Use squash merges".into(),
        tags: vec!["git".into()],
        status: RecordStatus::Active,
        scope,
        source: RuleSource::User,
        reason: Some("agreed".into()),
        proposed_by: Sender::User,
        enforced_by: Vec::new(),
        last_confirmed_at: None,
        last_matched_at: None,
        created_at: UnixMillis(0),
        updated_at: UnixMillis(0),
    }
}

pub(super) fn view_json(scope: &Value) -> Value {
    json!({
        "record_id": RULE,
        "title": "Squash merges only",
        "body": "Use squash merges",
        "tags": ["git"],
        "status": "active",
        "scope": scope,
        "source": "user",
        "reason": "agreed",
        "proposed_by": { "type": "user" },
        "enforced_by": [],
        "created_at": 0,
        "updated_at": 0
    })
}

pub(super) fn sample_history() -> Vec<RecordVersion> {
    vec![
        RecordVersion {
            id: rid(RULE),
            body: "Use squash merges".into(),
            author: Sender::User,
            created_at: UnixMillis(0),
            status: RecordStatus::Active,
        },
        RecordVersion {
            id: rid(OTHER),
            body: "Prefer squash".into(),
            author: Sender::User,
            created_at: UnixMillis(0),
            status: RecordStatus::Superseded,
        },
    ]
}

pub(super) fn history_json() -> Value {
    json!([
        {
            "id": RULE,
            "body": "Use squash merges",
            "author": { "type": "user" },
            "created_at": 0,
            "status": "active"
        },
        {
            "id": OTHER,
            "body": "Prefer squash",
            "author": { "type": "user" },
            "created_at": 0,
            "status": "superseded"
        }
    ])
}

pub(super) fn module_scope() -> RuleScope {
    RuleScope::Module {
        value: PlanNodeId::new(NODE),
    }
}

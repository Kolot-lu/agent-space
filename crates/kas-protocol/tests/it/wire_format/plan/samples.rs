//! Shared plan wire-format command sample builders.

use kas_protocol::{
    ClientMessage, Command, CommandOutput, EdgeKind, Estimate, Outcome, PlanEdge, PlanNodeId,
    PlanNodeInput, PlanNodeKind, PlanPhaseInput, ProjectId, RequestId, ServerMessage, TaskSize,
};
use serde_json::json;

use super::super::helpers::assert_wire;

pub(super) const PROJECT: &str = "00000000-0000-0000-0000-000000000001";
pub(super) const NODE: &str = "00000000-0000-0000-0000-000000000011";
pub(super) const OTHER: &str = "00000000-0000-0000-0000-000000000013";
pub(super) const PHASE: &str = "00000000-0000-0000-0000-000000000012";
pub(super) const TASK: &str = "00000000-0000-0000-0000-000000000010";

pub(super) fn assert_cmd(id: u32, command: Command, command_json: &serde_json::Value) {
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(id),
            command,
        },
        json!({
            "type": "request", "id": id, "command": command_json
        }),
    );
}

pub(super) fn assert_out(id: u32, output: CommandOutput, output_json: &serde_json::Value) {
    assert_wire(
        &ServerMessage::Response {
            id: RequestId(id),
            outcome: Outcome::Success { output },
        },
        json!({ "type": "response", "id": id, "outcome": { "status": "success", "output": output_json } }),
    );
}

pub(super) fn pid() -> ProjectId {
    ProjectId::new(PROJECT)
}

pub(super) fn nid(id: &str) -> PlanNodeId {
    PlanNodeId::new(id)
}

pub(super) fn node_input() -> PlanNodeInput {
    PlanNodeInput {
        kind: PlanNodeKind::Product,
        title: "Root".into(),
        description: "wire product".into(),
        stack: vec!["kas".into()],
        paths: Vec::new(),
        decisions: Vec::new(),
        parent: None,
        repo: None,
        order: Some(1),
    }
}

pub(super) fn node_input_json() -> serde_json::Value {
    json!({
        "kind": "product", "title": "Root", "description": "wire product",
        "stack": ["kas"], "paths": [], "decisions": [], "order": 1
    })
}

pub(super) fn phase_input() -> PlanPhaseInput {
    PlanPhaseInput {
        number: Some(1),
        name: "P1".into(),
        goal: "ship".into(),
        exit_criteria: vec!["done".into()],
    }
}

pub(super) fn phase_input_json() -> serde_json::Value {
    json!({ "number": 1, "name": "P1", "goal": "ship", "exit_criteria": ["done"] })
}

pub(super) fn edge() -> PlanEdge {
    PlanEdge {
        from: nid(NODE),
        to: nid(OTHER),
        kind: EdgeKind::DependsOn,
    }
}

pub(super) fn edge_json() -> serde_json::Value {
    json!({ "from": NODE, "to": OTHER, "kind": "depends_on" })
}

pub(super) fn size_estimate() -> Estimate {
    Estimate::Size(TaskSize::M)
}

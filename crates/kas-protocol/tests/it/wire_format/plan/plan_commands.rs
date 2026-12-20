//! Round-trip checks for plan commands.

use super::samples::{
    NODE, PHASE, PROJECT, TASK, assert_cmd, edge, edge_json, nid, node_input, node_input_json,
    phase_input, phase_input_json, pid, size_estimate,
};
use kas_protocol::{Command, Estimate, PhaseId, TaskId};
use serde_json::json;

#[test]
fn plan_read_commands_round_trip() {
    assert_cmd(
        1,
        Command::GetPlanOverview {
            project_id: pid(),
            depth: Some(2),
        },
        &json!({
            "type": "get_plan_overview", "project_id": PROJECT, "depth": 2
        }),
    );
    assert_cmd(
        2,
        Command::GetPlanNode {
            project_id: pid(),
            node_id: nid(NODE),
        },
        &json!({
            "type": "get_plan_node", "project_id": PROJECT, "node_id": NODE
        }),
    );
    assert_cmd(
        3,
        Command::GetPlanPhase {
            project_id: pid(),
            phase_id: PhaseId::new(PHASE),
        },
        &json!({
            "type": "get_plan_phase", "project_id": PROJECT, "phase_id": PHASE
        }),
    );
    assert_cmd(
        4,
        Command::GetPlanProgress { project_id: pid() },
        &json!({
            "type": "get_plan_progress", "project_id": PROJECT
        }),
    );
    assert_cmd(
        5,
        Command::GetPlanLayout {
            project_id: pid(),
            collapsed: vec![nid(NODE)],
        },
        &json!({
            "type": "get_plan_layout", "project_id": PROJECT, "collapsed": [NODE]
        }),
    );
}

#[test]
fn plan_write_commands_round_trip() {
    assert_cmd(
        6,
        Command::UpsertPlanNode {
            project_id: pid(),
            node_id: None,
            input: node_input(),
        },
        &json!({
            "type": "upsert_plan_node", "project_id": PROJECT, "input": node_input_json()
        }),
    );
    assert_cmd(
        7,
        Command::DeletePlanNode {
            project_id: pid(),
            node_id: nid(NODE),
            cascade: true,
        },
        &json!({
            "type": "delete_plan_node", "project_id": PROJECT, "node_id": NODE, "cascade": true
        }),
    );
    assert_cmd(
        8,
        Command::LinkPlanNodes {
            project_id: pid(),
            edge: edge(),
        },
        &json!({
            "type": "link_plan_nodes", "project_id": PROJECT, "edge": edge_json()
        }),
    );
    assert_cmd(
        9,
        Command::UnlinkPlanNodes {
            project_id: pid(),
            edge: edge(),
        },
        &json!({
            "type": "unlink_plan_nodes", "project_id": PROJECT, "edge": edge_json()
        }),
    );
    assert_cmd(
        10,
        Command::UpsertPlanPhase {
            project_id: pid(),
            phase_id: None,
            input: phase_input(),
        },
        &json!({
            "type": "upsert_plan_phase", "project_id": PROJECT, "input": phase_input_json()
        }),
    );
    assert_cmd(
        11,
        Command::DeletePlanPhase {
            project_id: pid(),
            phase_id: PhaseId::new(PHASE),
            reassign_to: None,
        },
        &json!({
            "type": "delete_plan_phase", "project_id": PROJECT, "phase_id": PHASE
        }),
    );
    assert_cmd(
        12,
        Command::SetTaskPlan {
            project_id: pid(),
            task_id: TaskId::new(TASK),
            phase_id: Some(PhaseId::new(PHASE)),
            node_ids: vec![nid(NODE)],
            estimate: Some(size_estimate()),
        },
        &json!({
            "type": "set_task_plan", "project_id": PROJECT, "task_id": TASK, "phase_id": PHASE,
            "node_ids": [NODE], "estimate": { "size": "m" }
        }),
    );
    assert_cmd(
        13,
        Command::SetTaskPlan {
            project_id: pid(),
            task_id: TaskId::new(TASK),
            phase_id: None,
            node_ids: Vec::new(),
            estimate: Some(Estimate::Hours(3.5)),
        },
        &json!({
            "type": "set_task_plan", "project_id": PROJECT, "task_id": TASK,
            "node_ids": [], "estimate": { "hours": 3.5 }
        }),
    );
}

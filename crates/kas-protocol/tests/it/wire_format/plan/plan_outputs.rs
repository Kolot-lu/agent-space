//! Round-trip checks for plan command outputs.

use super::output_samples::{
    box_json, deleted, layout, node_detail, node_detail_json, overview, overview_json,
    phase_detail, phase_detail_json, plan_node, plan_node_json, plan_phase, plan_phase_json,
    progress_report, progress_report_json,
};
use super::samples::assert_out;
use kas_protocol::CommandOutput;
use serde_json::json;

#[test]
fn plan_outputs_round_trip() {
    assert_out(
        1,
        CommandOutput::PlanOverview {
            overview: overview(),
        },
        &json!({
            "type": "plan_overview", "overview": overview_json()
        }),
    );
    assert_out(
        2,
        CommandOutput::PlanNodeDetail {
            detail: node_detail(),
        },
        &json!({
            "type": "plan_node_detail", "detail": node_detail_json()
        }),
    );
    assert_out(
        3,
        CommandOutput::PlanPhaseDetail {
            detail: phase_detail(),
        },
        &json!({
            "type": "plan_phase_detail", "detail": phase_detail_json()
        }),
    );
    assert_out(
        4,
        CommandOutput::PlanProgress {
            report: progress_report(),
        },
        &json!({
            "type": "plan_progress", "report": progress_report_json()
        }),
    );
    assert_out(
        5,
        CommandOutput::PlanLayout { layout: layout() },
        &json!({
            "type": "plan_layout", "layout": { "boxes": [box_json()] }
        }),
    );
    assert_out(
        6,
        CommandOutput::PlanNode { node: plan_node() },
        &json!({
            "type": "plan_node", "node": plan_node_json()
        }),
    );
    assert_out(
        7,
        CommandOutput::PlanDeleted { deleted: deleted() },
        &json!({
            "type": "plan_deleted", "deleted": { "count": 2 }
        }),
    );
    assert_out(
        8,
        CommandOutput::PlanPhase {
            phase: plan_phase(),
        },
        &json!({
            "type": "plan_phase", "phase": plan_phase_json()
        }),
    );
}

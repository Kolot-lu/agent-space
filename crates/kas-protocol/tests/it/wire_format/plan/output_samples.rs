//! Shared plan wire-format output sample builders.

use super::samples::{NODE, PHASE, PROJECT, TASK, nid, pid};
use kas_protocol::{
    Confidence, Forecast, NodeBox, NodeDetail, NodeStatus, NodeView, PhaseDetail, PhaseId,
    PhaseView, PlanCrumb, PlanDeleted, PlanLayout, PlanNode, PlanNodeKind, PlanOverview, PlanPhase,
    Progress, ProgressReport, Task, TaskId, TaskSpec, TaskStatus, UnixMillis,
};
use serde_json::json;

pub(super) fn empty_progress() -> Progress {
    Progress {
        status: NodeStatus::Empty,
        percent: 0,
        tasks_total: 0,
        tasks_done: 0,
        hours_total: 0.0,
        hours_done: 0.0,
    }
}

pub(super) fn empty_progress_json() -> serde_json::Value {
    json!({ "status": "empty", "percent": 0, "tasks_total": 0, "tasks_done": 0, "hours_total": 0.0, "hours_done": 0.0 })
}

pub(super) fn low_forecast() -> Forecast {
    Forecast {
        p50_hours: 12.0,
        p85_hours: 12.0,
        samples: 0,
        confidence: Confidence::Low,
    }
}

pub(super) fn low_forecast_json() -> serde_json::Value {
    json!({ "p50_hours": 12.0, "p85_hours": 12.0, "samples": 0, "confidence": "low" })
}

pub(super) fn plan_node() -> PlanNode {
    PlanNode {
        id: nid(NODE),
        project_id: pid(),
        parent: None,
        kind: PlanNodeKind::Product,
        title: "Canvas".into(),
        description: "laid out".into(),
        stack: vec!["ui".into()],
        paths: Vec::new(),
        decisions: Vec::new(),
        repo: None,
        order: 2,
        source: None,
        reconciliation: None,
        reconciliation_accepted: false,
        created_at: UnixMillis(0),
        updated_at: UnixMillis(0),
    }
}

pub(super) fn plan_node_json() -> serde_json::Value {
    json!({
        "id": NODE, "project_id": PROJECT, "kind": "product", "title": "Canvas", "description": "laid out",
        "stack": ["ui"], "paths": [], "decisions": [], "order": 2, "reconciliation_accepted": false,
        "created_at": 0, "updated_at": 0
    })
}

pub(super) fn plan_phase() -> PlanPhase {
    PlanPhase {
        id: PhaseId::new(PHASE),
        project_id: pid(),
        number: 1,
        name: "P1".into(),
        goal: "ship".into(),
        exit_criteria: vec!["done".into()],
        created_at: UnixMillis(0),
    }
}

pub(super) fn plan_phase_json() -> serde_json::Value {
    json!({
        "id": PHASE, "project_id": PROJECT, "number": 1, "name": "P1", "goal": "ship",
        "exit_criteria": ["done"], "created_at": 0
    })
}

fn node_view() -> NodeView {
    NodeView {
        node: plan_node(),
        progress: empty_progress(),
        roles: Vec::new(),
    }
}

fn phase_view() -> PhaseView {
    PhaseView {
        phase: plan_phase(),
        progress: empty_progress(),
        forecast: Some(low_forecast()),
    }
}

pub(super) fn overview() -> PlanOverview {
    PlanOverview {
        nodes: vec![node_view()],
        edges: Vec::new(),
        phases: vec![phase_view()],
        product: empty_progress(),
        product_forecast: Some(low_forecast()),
    }
}

pub(super) fn overview_json() -> serde_json::Value {
    json!({
        "nodes": [{ "node": plan_node_json(), "progress": empty_progress_json(), "roles": [] }],
        "edges": [],
        "phases": [{ "phase": plan_phase_json(), "progress": empty_progress_json(), "forecast": low_forecast_json() }],
        "product": empty_progress_json(),
        "product_forecast": low_forecast_json()
    })
}

pub(super) fn node_detail() -> NodeDetail {
    NodeDetail {
        view: node_view(),
        breadcrumb: vec![PlanCrumb {
            id: nid(NODE),
            title: "Product".into(),
        }],
        children: Vec::new(),
        tasks: Vec::new(),
        edges: Vec::new(),
        decisions: Vec::new(),
    }
}

pub(super) fn node_detail_json() -> serde_json::Value {
    json!({
        "view": { "node": plan_node_json(), "progress": empty_progress_json(), "roles": [] },
        "breadcrumb": [{ "id": NODE, "title": "Product" }],
        "children": [], "tasks": [], "edges": [], "decisions": []
    })
}

fn sample_task() -> Task {
    Task {
        id: TaskId::new(TASK),
        project_id: pid(),
        phase_id: Some(PhaseId::new(PHASE)),
        title: "Do it".into(),
        spec: TaskSpec {
            description: String::new(),
            steps: Vec::new(),
            files: Vec::new(),
            acceptance: Vec::new(),
        },
        role: "core".into(),
        status: TaskStatus::Todo,
        assignee: None,
        depends_on: Vec::new(),
        active_ms: 0,
        summary: None,
        edits: None,
        text_changed_after_hand_in: None,
        cancellation: None,
        decisions: None,
        links: None,
    }
}

fn sample_task_json() -> serde_json::Value {
    json!({
        "id": TASK, "project_id": PROJECT, "phase_id": PHASE, "title": "Do it",
        "spec": { "description": "", "steps": [], "files": [], "acceptance": [] },
        "role": "core", "status": { "type": "todo" }, "depends_on": [], "active_ms": 0
    })
}

pub(super) fn phase_detail() -> PhaseDetail {
    PhaseDetail {
        view: phase_view(),
        tasks: vec![sample_task()],
    }
}

pub(super) fn phase_detail_json() -> serde_json::Value {
    json!({
        "view": { "phase": plan_phase_json(), "progress": empty_progress_json(), "forecast": low_forecast_json() },
        "tasks": [sample_task_json()]
    })
}

pub(super) fn progress_report() -> ProgressReport {
    ProgressReport {
        product: empty_progress(),
        phases: vec![phase_view()],
        product_forecast: Some(low_forecast()),
    }
}

pub(super) fn progress_report_json() -> serde_json::Value {
    json!({
        "product": empty_progress_json(),
        "phases": [{ "phase": plan_phase_json(), "progress": empty_progress_json(), "forecast": low_forecast_json() }],
        "product_forecast": low_forecast_json()
    })
}

pub(super) fn layout() -> PlanLayout {
    PlanLayout {
        boxes: vec![NodeBox {
            id: nid(NODE),
            x: 0.0,
            y: 0.0,
            w: 220.0,
            h: 64.0,
        }],
    }
}

pub(super) fn box_json() -> serde_json::Value {
    json!({ "id": NODE, "x": 0.0, "y": 0.0, "w": 220.0, "h": 64.0 })
}

pub(super) fn deleted() -> PlanDeleted {
    PlanDeleted { count: 2 }
}

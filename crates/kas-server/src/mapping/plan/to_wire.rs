//! Application plan views → wire DTOs.

use crate::mapping::task::task;
use crate::mapping::time::unix_millis;
use kas_app::{
    NodeDetail as AppNodeDetail, NodeView as AppNodeView, PhaseDetail as AppPhaseDetail,
    PhaseView as AppPhaseView, PlanOverview as AppOverview, ProgressReport as AppProgress,
    TaskBrief as AppBrief,
};
use kas_domain::{
    self as domain, Confidence as DomainConfidence, EdgeKind as DomainEdge,
    NodeStatus as DomainStatus, PlanNodeKind as DomainKind, PlanPath as DomainPath,
    Reconciliation as DomainRec,
};
use kas_protocol::{
    self as wire, Confidence, EdgeKind, Forecast, NodeBox, NodeDetail, NodeStatus, NodeView,
    PhaseDetail, PhaseView, PlanCrumb, PlanDecision, PlanDeleted, PlanEdge, PlanLayout, PlanNode,
    PlanNodeId, PlanNodeKind, PlanOverview, PlanPath, PlanPhase, Progress, ProgressReport,
    Reconciliation, SourceRef, TaskBrief,
};

/// Maps a stored node onto the wire DTO.
#[must_use]
pub(crate) fn plan_node(node: &domain::PlanNode) -> PlanNode {
    PlanNode {
        id: node_id(node.id()),
        project_id: wire::ProjectId::new(node.project().to_string()),
        parent: node.parent().map(node_id),
        kind: node_kind(node.kind()),
        title: node.title().to_owned(),
        description: node.description().to_owned(),
        stack: node.stack().to_vec(),
        paths: node.paths().iter().map(plan_path).collect(),
        decisions: node
            .decisions()
            .iter()
            .map(|id| wire::MemoryRecordId::new(id.to_string()))
            .collect(),
        repo: node.repo().map(|id| wire::RepoId::new(id.to_string())),
        order: node.order(),
        source: node.source().map(source_ref),
        reconciliation: node.reconciliation().map(reconciliation),
        reconciliation_accepted: node.reconciliation_accepted(),
        created_at: unix_millis(node.created_at()),
        updated_at: unix_millis(node.updated_at()),
    }
}

/// Maps a stored phase onto the wire DTO.
#[must_use]
pub(crate) fn plan_phase(phase: &domain::Phase) -> PlanPhase {
    PlanPhase {
        id: wire::PhaseId::new(phase.id().to_string()),
        project_id: wire::ProjectId::new(phase.project().to_string()),
        number: phase.number(),
        name: phase.name().to_owned(),
        goal: phase.goal().to_owned(),
        exit_criteria: phase.exit_criteria().to_vec(),
        created_at: unix_millis(phase.created_at()),
    }
}

/// Maps an overview onto the wire DTO.
#[must_use]
pub(crate) fn plan_overview(view: &AppOverview) -> PlanOverview {
    PlanOverview {
        nodes: view.nodes.iter().map(node_view).collect(),
        edges: view.edges.iter().map(plan_edge).collect(),
        phases: view.phases.iter().map(phase_view).collect(),
        product: progress(view.product),
        product_forecast: view.product_forecast.map(forecast),
    }
}

/// Maps node detail onto the wire DTO.
#[must_use]
pub(crate) fn node_detail(detail: &AppNodeDetail) -> NodeDetail {
    NodeDetail {
        view: node_view(&detail.view),
        breadcrumb: detail
            .breadcrumb
            .iter()
            .map(|(id, title)| PlanCrumb {
                id: node_id(*id),
                title: title.clone(),
            })
            .collect(),
        children: detail.children.iter().map(node_view).collect(),
        tasks: detail.tasks.iter().map(task_brief).collect(),
        edges: detail.edges.iter().map(plan_edge).collect(),
        decisions: detail
            .decisions
            .iter()
            .map(|(id, title)| PlanDecision {
                id: wire::MemoryRecordId::new(id.to_string()),
                title: title.clone(),
            })
            .collect(),
    }
}

/// Maps phase detail onto the wire DTO.
#[must_use]
pub(crate) fn phase_detail(detail: &AppPhaseDetail) -> PhaseDetail {
    PhaseDetail {
        view: phase_view(&detail.view),
        tasks: detail.tasks.iter().map(task).collect(),
    }
}

/// Maps a progress report onto the wire DTO.
#[must_use]
pub(crate) fn progress_report(report: &AppProgress) -> ProgressReport {
    ProgressReport {
        product: progress(report.product),
        phases: report.phases.iter().map(phase_view).collect(),
        product_forecast: report.product_forecast.map(forecast),
    }
}

/// Maps layout boxes onto the wire DTO.
#[must_use]
pub(crate) fn plan_layout(boxes: &[domain::NodeBox]) -> PlanLayout {
    PlanLayout {
        boxes: boxes
            .iter()
            .map(|item| NodeBox {
                id: node_id(item.id),
                x: item.x,
                y: item.y,
                w: item.w,
                h: item.h,
            })
            .collect(),
    }
}

/// Maps a delete count onto the wire DTO.
#[must_use]
pub(crate) fn plan_deleted(count: u32) -> PlanDeleted {
    PlanDeleted { count }
}

fn node_view(view: &AppNodeView) -> NodeView {
    NodeView {
        node: plan_node(&view.node),
        progress: progress(view.progress),
        roles: view
            .roles
            .iter()
            .map(|role| role.as_str().to_owned())
            .collect(),
    }
}

fn phase_view(view: &AppPhaseView) -> PhaseView {
    PhaseView {
        phase: plan_phase(&view.phase),
        progress: progress(view.progress),
        forecast: view.forecast.map(forecast),
    }
}

fn task_brief(brief: &AppBrief) -> TaskBrief {
    TaskBrief {
        id: wire::TaskId::new(brief.id.to_string()),
        title: brief.title.as_str().to_owned(),
        role: brief.role.as_str().to_owned(),
        status: crate::mapping::task::task_status(&brief.status),
    }
}

fn plan_edge(edge: &domain::PlanEdge) -> PlanEdge {
    PlanEdge {
        from: node_id(edge.from),
        to: node_id(edge.to),
        kind: edge_kind(edge.kind),
    }
}

fn progress(value: domain::Progress) -> Progress {
    Progress {
        status: node_status(value.status),
        percent: value.percent,
        tasks_total: value.tasks_total,
        tasks_done: value.tasks_done,
        hours_total: value.hours_total,
        hours_done: value.hours_done,
    }
}

fn forecast(value: domain::Forecast) -> Forecast {
    Forecast {
        p50_hours: value.p50_hours,
        p85_hours: value.p85_hours,
        samples: value.samples,
        confidence: confidence(value.confidence),
    }
}

fn plan_path(path: &DomainPath) -> PlanPath {
    PlanPath {
        repo: path.repo.map(|id| wire::RepoId::new(id.to_string())),
        path: path.path.clone(),
    }
}

fn source_ref(source: &domain::SourceRef) -> SourceRef {
    SourceRef {
        file: source.file.clone(),
        line: source.line,
    }
}

fn node_id(id: domain::PlanNodeId) -> PlanNodeId {
    PlanNodeId::new(id.to_string())
}

fn node_kind(kind: DomainKind) -> PlanNodeKind {
    match kind {
        DomainKind::Product => PlanNodeKind::Product,
        DomainKind::Area => PlanNodeKind::Area,
        DomainKind::Module => PlanNodeKind::Module,
        DomainKind::Feature => PlanNodeKind::Feature,
    }
}

fn edge_kind(kind: DomainEdge) -> EdgeKind {
    match kind {
        DomainEdge::DependsOn => EdgeKind::DependsOn,
        DomainEdge::Uses => EdgeKind::Uses,
    }
}

fn node_status(status: DomainStatus) -> NodeStatus {
    match status {
        DomainStatus::Empty => NodeStatus::Empty,
        DomainStatus::Todo => NodeStatus::Todo,
        DomainStatus::InProgress => NodeStatus::InProgress,
        DomainStatus::NeedsYou => NodeStatus::NeedsYou,
        DomainStatus::Done => NodeStatus::Done,
    }
}

fn confidence(value: DomainConfidence) -> Confidence {
    match value {
        DomainConfidence::Low => Confidence::Low,
        DomainConfidence::Medium => Confidence::Medium,
        DomainConfidence::High => Confidence::High,
    }
}

fn reconciliation(value: DomainRec) -> Reconciliation {
    match value {
        DomainRec::Confirmed => Reconciliation::Confirmed,
        DomainRec::MarkedDoneLooksMissing => Reconciliation::MarkedDoneLooksMissing,
        DomainRec::MarkedTodoLooksDone => Reconciliation::MarkedTodoLooksDone,
        DomainRec::Unknown => Reconciliation::Unknown,
    }
}

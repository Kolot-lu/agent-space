//! Short labels used in plan MCP text.

use kas_domain::{Confidence, EdgeKind, NodeStatus, PlanNodeKind, TaskStatus};

pub(super) fn kind_label(kind: PlanNodeKind) -> &'static str {
    match kind {
        PlanNodeKind::Product => "product",
        PlanNodeKind::Area => "area",
        PlanNodeKind::Module => "module",
        PlanNodeKind::Feature => "feature",
    }
}

pub(super) fn status_label(status: NodeStatus) -> &'static str {
    match status {
        NodeStatus::Empty => "empty",
        NodeStatus::Todo => "todo",
        NodeStatus::InProgress => "in_progress",
        NodeStatus::NeedsYou => "needs_you",
        NodeStatus::Done => "done",
    }
}

pub(super) fn confidence_label(confidence: Confidence) -> &'static str {
    match confidence {
        Confidence::Low => "low",
        Confidence::Medium => "medium",
        Confidence::High => "high",
    }
}

pub(super) fn edge_kind_label(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::DependsOn => "depends_on",
        EdgeKind::Uses => "uses",
    }
}

pub(super) fn task_status_label(status: &TaskStatus) -> &'static str {
    match status {
        TaskStatus::Todo => "todo",
        TaskStatus::InProgress => "in_progress",
        TaskStatus::Review => "review",
        TaskStatus::Done => "done",
        TaskStatus::Blocked { .. } => "blocked",
        TaskStatus::Cancelled => "cancelled",
    }
}

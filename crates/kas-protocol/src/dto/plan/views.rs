//! Plan views, details, overview, progress report and canvas layout.

use super::node::{PlanEdge, PlanNode};
use super::phase::{Forecast, PlanPhase, Progress};
use crate::dto::{Task, TaskStatus};
use crate::ids::{MemoryRecordId, PlanNodeId, TaskId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Node plus derived progress and the roles of its open tasks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct NodeView {
    /// Stored node.
    pub node: PlanNode,
    /// Roll-up of tasks on this node and its descendants.
    pub progress: Progress,
    /// Roles of open tasks linked to this node or a descendant.
    pub roles: Vec<String>,
}

/// Phase plus derived progress and the duration forecast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PhaseView {
    /// Stored phase.
    pub phase: PlanPhase,
    /// Roll-up of tasks in this phase.
    pub progress: Progress,
    /// Duration forecast for remaining work in this phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub forecast: Option<Forecast>,
}

/// Depth-limited plan tree with edges, phases and product progress.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PlanOverview {
    /// Nodes at depth `0..=depth` (root is depth 0). All nodes when depth is omitted.
    pub nodes: Vec<NodeView>,
    /// Edges of the project.
    pub edges: Vec<PlanEdge>,
    /// Phases with derived progress.
    pub phases: Vec<PhaseView>,
    /// Product-level progress.
    pub product: Progress,
    /// Forecast for every not-done task of the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub product_forecast: Option<Forecast>,
}

/// Compact task row for node detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskBrief {
    /// Task id.
    pub id: TaskId,
    /// Title.
    pub title: String,
    /// Owning role.
    pub role: String,
    /// Current status.
    pub status: TaskStatus,
}

/// One ancestor or the node itself on a breadcrumb.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlanCrumb {
    /// Node id.
    pub id: PlanNodeId,
    /// Title.
    pub title: String,
}

/// Linked decision as id and title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlanDecision {
    /// Record id.
    pub id: MemoryRecordId,
    /// Title; empty until memory lookup is wired.
    pub title: String,
}

/// One node with breadcrumb, children, linked tasks, edges and decisions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct NodeDetail {
    /// The requested node.
    pub view: NodeView,
    /// Ancestors from the product root through this node.
    pub breadcrumb: Vec<PlanCrumb>,
    /// Direct children.
    pub children: Vec<NodeView>,
    /// Tasks that point at this node.
    pub tasks: Vec<TaskBrief>,
    /// Edges that touch this node.
    pub edges: Vec<PlanEdge>,
    /// Linked decisions.
    pub decisions: Vec<PlanDecision>,
}

/// Phase plus the tasks that belong to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PhaseDetail {
    /// The requested phase.
    pub view: PhaseView,
    /// Tasks assigned to this phase.
    pub tasks: Vec<Task>,
}

/// Product progress and per-phase progress.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ProgressReport {
    /// Product-level progress.
    pub product: Progress,
    /// Phases with derived progress.
    pub phases: Vec<PhaseView>,
    /// Forecast for every not-done task of the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub product_forecast: Option<Forecast>,
}

/// Axis-aligned box of one laid-out node, in logical coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct NodeBox {
    /// Node that occupies the box.
    pub id: PlanNodeId,
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// Canvas boxes for the currently visible plan tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PlanLayout {
    /// One box per visible node.
    pub boxes: Vec<NodeBox>,
}

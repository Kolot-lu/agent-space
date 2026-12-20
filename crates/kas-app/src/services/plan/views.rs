//! Read models returned by [`super::PlanService`]. Copied from the planning contract.

use kas_domain::{
    Estimate, Forecast, MemoryRecordId, Phase, PhaseId, PlanEdge, PlanNode, PlanNodeId, Progress,
    RoleName, Task, TaskId, TaskStatus, TaskTitle,
};

/// Node plus derived progress and the roles of its open tasks.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeView {
    /// Stored node.
    pub node: PlanNode,
    /// Roll-up of tasks on this node and its descendants.
    pub progress: Progress,
    /// Roles of open tasks linked to this node or a descendant.
    pub roles: Vec<RoleName>,
}

/// Depth-limited plan tree with edges, phases and product progress.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanOverview {
    /// Nodes at depth `0..=depth` (root is depth 0). All nodes when depth is omitted.
    pub nodes: Vec<NodeView>,
    /// Edges of the project.
    pub edges: Vec<PlanEdge>,
    /// Phases with derived progress.
    pub phases: Vec<PhaseView>,
    /// Product-level progress.
    pub product: Progress,
    /// Forecast for every not-done task of the project. `None` only when the project has no tasks.
    pub product_forecast: Option<Forecast>,
}

/// Phase plus derived progress and the duration forecast.
#[derive(Debug, Clone, PartialEq)]
pub struct PhaseView {
    /// Stored phase.
    pub phase: Phase,
    /// Roll-up of tasks in this phase.
    pub progress: Progress,
    /// Duration forecast for remaining work in this phase.
    pub forecast: Option<Forecast>,
}

/// One node with breadcrumb, children, linked tasks, edges and decisions.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeDetail {
    /// The requested node.
    pub view: NodeView,
    /// Ancestors from the product root through this node: `(id, title)`.
    pub breadcrumb: Vec<(PlanNodeId, String)>,
    /// Direct children.
    pub children: Vec<NodeView>,
    /// Tasks that point at this node.
    pub tasks: Vec<TaskBrief>,
    /// Edges that touch this node.
    pub edges: Vec<PlanEdge>,
    /// Linked decisions as `(id, title)`. Titles are empty until memory lookup is wired.
    pub decisions: Vec<(MemoryRecordId, String)>,
}

/// Phase plus the tasks that belong to it.
#[derive(Debug, Clone, PartialEq)]
pub struct PhaseDetail {
    /// The requested phase.
    pub view: PhaseView,
    /// Tasks assigned to this phase.
    pub tasks: Vec<Task>,
}

/// Compact task row for node detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskBrief {
    /// Task id.
    pub id: TaskId,
    /// Title.
    pub title: TaskTitle,
    /// Owning role.
    pub role: RoleName,
    /// Current status.
    pub status: TaskStatus,
}

/// Product progress and per-phase progress.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressReport {
    /// Product-level progress.
    pub product: Progress,
    /// Phases with derived progress.
    pub phases: Vec<PhaseView>,
    /// Forecast for every not-done task of the project. `None` only when the project has no tasks.
    pub product_forecast: Option<Forecast>,
}

/// Replaces a task's phase, linked nodes and estimate.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskPlanInput {
    /// Phase to assign, or `None` to clear.
    pub phase: Option<PhaseId>,
    /// Plan nodes to link. Empty clears the links.
    pub nodes: Vec<PlanNodeId>,
    /// Estimate to store, or `None` to clear.
    pub estimate: Option<Estimate>,
}

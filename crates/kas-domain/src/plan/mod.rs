//! Built-in plan: node tree, phases, derived progress, duration forecast and tree layout.

mod entity;
mod forecast;
mod layout;
mod node;
mod phase;
mod rollup;
mod validate;

pub use forecast::{Confidence, DurationSample, Forecast, RemainingTask, forecast};
pub use layout::{LayoutOptions, NodeBox, layout_tree};
pub use node::{
    EdgeKind, NodeInput, PlanEdge, PlanNode, PlanNodeKind, PlanPath, Reconciliation, SourceRef,
    check_parent,
};
pub use phase::{Phase, PhaseInput};
pub use rollup::{
    NodeStatus, Progress, TaskFacts, rollup_all, rollup_nodes, rollup_phase, task_progress,
};

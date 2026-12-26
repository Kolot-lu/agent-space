//! Built-in plan: node tree, phases, derived progress, duration forecast and tree layout.

mod entity;
mod forecast;
mod import;
mod layout;
mod node;
mod phase;
mod rollup;
mod validate;

pub use forecast::{Confidence, DurationSample, Forecast, RemainingTask, forecast};
pub use import::{
    Evidence, ImportNode, ImportPhase, ImportStatus, ImportTask, MAX_IMPORT_FILE_BYTES,
    MAX_IMPORT_NODES, MAX_IMPORT_TASKS, Outline, OutlineEntry, OutlineError, OutlinePhase,
    ParseHints, ParsedPlan, PlanPathError, check_plan_file_path, outline_to_plan, parse_plan,
    parse_plan_with, reconcile_import_task, reconcile_item, reconcile_spec, task_spec_text,
    worst_verdict,
};
pub use layout::{LayoutOptions, NodeBox, layout_tree};
pub use node::{
    EdgeKind, NodeInput, PlanEdge, PlanNode, PlanNodeKind, PlanPath, Reconciliation, SourceRef,
    check_parent,
};
pub use phase::{Phase, PhaseInput};
pub use rollup::{
    NodeStatus, Progress, TaskFacts, rollup_all, rollup_nodes, rollup_phase, task_progress,
};

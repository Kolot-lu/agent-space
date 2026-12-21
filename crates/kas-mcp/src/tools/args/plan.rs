//! Plan tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

/// `get_plan_overview` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct GetPlanOverviewArgs {
    /// Maximum tree depth; root is 0. Omitted returns the whole tree.
    #[serde(default)]
    pub depth: Option<u32>,
}

/// `get_plan_node` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetPlanNodeArgs {
    /// Plan node id (full uuid or unique short prefix).
    pub id: String,
}

/// `get_phase` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetPhaseArgs {
    /// Phase id (full uuid or unique short prefix).
    pub id: String,
}

/// `upsert_plan_node` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct UpsertPlanNodeArgs {
    /// Existing node id to update. Omitted creates a node.
    #[serde(default)]
    pub id: Option<String>,
    /// Parent node id. Required except for the product root.
    #[serde(default)]
    pub parent: Option<String>,
    /// Node kind: `product`, `area`, `module` or `feature`.
    pub kind: String,
    /// Node title.
    pub title: String,
    /// Optional description.
    #[serde(default)]
    pub description: Option<String>,
    /// Optional stack labels.
    #[serde(default)]
    pub stack: Option<Vec<String>>,
    /// Optional paths. A `name:path` prefix selects that repo; otherwise the node repo, else primary.
    #[serde(default)]
    pub paths: Option<Vec<String>>,
    /// Optional decision record ids.
    #[serde(default)]
    pub decisions: Option<Vec<String>>,
    /// Optional repository id.
    #[serde(default)]
    pub repo: Option<String>,
    /// Optional sibling order. Omitted appends.
    #[serde(default)]
    pub order: Option<u32>,
}

/// `delete_plan_node` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct DeletePlanNodeArgs {
    /// Plan node id.
    pub id: String,
    /// When true, delete the subtree.
    #[serde(default)]
    pub cascade: Option<bool>,
}

/// `link_nodes` / `unlink_nodes` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct LinkNodesArgs {
    /// Source node id.
    pub from: String,
    /// Target node id.
    pub to: String,
    /// Edge kind: `depends_on` or `uses`.
    pub kind: String,
}

/// `upsert_phase` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct UpsertPhaseArgs {
    /// Existing phase id to update. Omitted creates a phase.
    #[serde(default)]
    pub id: Option<String>,
    /// 1-based number. Omitted appends.
    #[serde(default)]
    pub number: Option<u32>,
    /// Phase name.
    pub name: String,
    /// Optional goal.
    #[serde(default)]
    pub goal: Option<String>,
    /// Optional exit criteria.
    #[serde(default)]
    pub exit_criteria: Option<Vec<String>>,
}

/// `delete_phase` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct DeletePhaseArgs {
    /// Phase id.
    pub id: String,
    /// Phase that receives this phase's tasks.
    #[serde(default)]
    pub reassign_to: Option<String>,
}

/// `set_task_plan` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetTaskPlanArgs {
    /// Task id.
    pub task: String,
    /// Phase id, or omit to clear.
    #[serde(default)]
    pub phase: Option<String>,
    /// Plan node ids. Omit or empty clears the links.
    #[serde(default)]
    pub nodes: Option<Vec<String>>,
    /// Size (`s`/`m`/`l`) or hours. Omit to clear.
    #[serde(default)]
    pub estimate: Option<Value>,
}

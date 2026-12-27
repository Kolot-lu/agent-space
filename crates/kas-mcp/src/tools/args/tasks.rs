//! Tasks tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `create_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CreateTaskArgs {
    /// Task title.
    pub title: String,
    /// Role that should own the work.
    pub role: String,
    /// Optional free-form description.
    #[serde(default)]
    pub description: Option<String>,
    /// Optional phase id (full uuid or unique short prefix).
    #[serde(default)]
    pub phase: Option<String>,
    /// Optional plan node ids.
    #[serde(default)]
    pub nodes: Option<Vec<String>>,
    /// Optional size (`s`/`m`/`l`) or hours.
    #[serde(default)]
    pub estimate: Option<serde_json::Value>,
}

/// `update_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct UpdateTaskArgs {
    /// Task id (uuid).
    pub task: String,
    /// Workflow command: start, `submit_for_review`, approve, `request_changes`, block, unblock,
    /// cancel, reopen.
    pub command: String,
    /// Required when `command` is `request_changes` (1..=4000 characters after trim).
    /// With `cancel`, the optional reason (up to 500 characters).
    #[serde(default)]
    pub comment: Option<String>,
    /// With `approve`: mark the task done without merging its branch.
    #[serde(default)]
    pub close_without_merge: bool,
}

/// `edit_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct EditTaskArgs {
    /// Task id (uuid).
    pub task: String,
    /// New title; left out, the title stays.
    #[serde(default)]
    pub title: Option<String>,
    /// New description; left out, the description stays.
    #[serde(default)]
    pub description: Option<String>,
}

/// `get_task_review` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetTaskReviewArgs {
    /// Task id (uuid).
    pub task: String,
}

/// `list_checkpoints` / `create_checkpoint` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CheckpointTaskArgs {
    /// Task id (uuid).
    pub task: String,
}

/// `create_checkpoint` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CreateCheckpointArgs {
    /// Task id (uuid).
    pub task: String,
    /// Checkpoint label (1..=200 characters after trim).
    pub label: String,
}

/// `get_checkpoint_diff` / `rollback_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CheckpointNumberArgs {
    /// Task id (uuid).
    pub task: String,
    /// Checkpoint number.
    pub number: u32,
}

/// `assign_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AssignTaskArgs {
    /// Task id (uuid).
    pub task: String,
    /// Agent id to assign, or empty/omit to clear.
    #[serde(default)]
    pub agent: Option<String>,
}

/// `answer_permission` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AnswerPermissionArgs {
    /// Permission request id (uuid).
    pub id: String,
    /// Option id to select.
    pub choice: String,
}

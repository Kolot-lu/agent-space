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

/// `list_tasks` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct ListTasksArgs {
    /// `open` (the default), `all`, or one status.
    #[serde(default)]
    pub status: Option<String>,
    /// Phase id or name.
    #[serde(default)]
    pub phase: Option<String>,
    /// Role name.
    #[serde(default)]
    pub role: Option<String>,
    /// Agent name or id, or `none` for tasks nobody has.
    #[serde(default)]
    pub assignee: Option<String>,
    /// Words to find in the title or description.
    #[serde(default)]
    pub text: Option<String>,
    /// Tasks per page: 30 by default, at most 100.
    #[serde(default)]
    pub limit: Option<u32>,
    /// The id the previous page ended with.
    #[serde(default)]
    pub after: Option<String>,
}

/// `get_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetTaskArgs {
    /// Task id, in full or its first 8 characters or more.
    pub task: String,
}

/// `update_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct UpdateTaskArgs {
    /// Task id, or its first 8 characters or more.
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
    /// Task id, or its first 8 characters or more.
    pub task: String,
    /// New title; left out, the title stays.
    #[serde(default)]
    pub title: Option<String>,
    /// New description; left out, the description stays.
    #[serde(default)]
    pub description: Option<String>,
}

/// `add_task_decision` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AddTaskDecisionArgs {
    /// Task id, or its first 8 characters or more.
    pub task: String,
    /// What was decided (1..=1000 characters).
    pub text: String,
}

/// `remove_task_decision` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RemoveTaskDecisionArgs {
    /// Task id, or its first 8 characters or more.
    pub task: String,
    /// The decision's number, as `get_task` shows it.
    pub number: u32,
}

/// `link_tasks` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct LinkTasksArgs {
    /// Task id the link reads from, or its first 8 characters or more.
    pub task: String,
    /// The task it points to, the same way.
    pub other: String,
    /// `needs`, `with` or `follow_up_of`.
    pub kind: String,
    /// Removes the link instead of adding it.
    #[serde(default)]
    pub remove: bool,
}

/// `get_task_review` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetTaskReviewArgs {
    /// Task id, or its first 8 characters or more.
    pub task: String,
}

/// `list_checkpoints` / `create_checkpoint` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CheckpointTaskArgs {
    /// Task id, or its first 8 characters or more.
    pub task: String,
}

/// `create_checkpoint` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CreateCheckpointArgs {
    /// Task id, or its first 8 characters or more.
    pub task: String,
    /// Checkpoint label (1..=200 characters after trim).
    pub label: String,
}

/// `get_checkpoint_diff` / `rollback_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CheckpointNumberArgs {
    /// Task id, or its first 8 characters or more.
    pub task: String,
    /// Checkpoint number.
    pub number: u32,
}

/// `assign_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AssignTaskArgs {
    /// Task id, or its first 8 characters or more.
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

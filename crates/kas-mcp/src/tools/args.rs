//! JSON-schema argument structs for MCP tools.

use schemars::JsonSchema;
use serde::Deserialize;

/// `send_message` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SendMessageArgs {
    /// Recipient: agent uuid, `agent:<uuid>`, `role:<name>`, or `broadcast`.
    pub to: String,
    /// Message kind: question, answer, handoff, `contract_changed`, note.
    pub kind: String,
    /// Subject line.
    pub subject: String,
    /// Body text.
    pub body: String,
}

/// `read_inbox` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ReadInboxArgs {
    /// When true, only unread messages.
    #[serde(default)]
    pub unread_only: bool,
}

/// `spawn_agent` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SpawnAgentArgs {
    /// Agent name slug.
    pub name: String,
    /// Role slug.
    pub role: String,
    /// Provider id (required when `model` is set; otherwise resolved from settings).
    #[serde(default)]
    pub provider: Option<String>,
    /// Optional model id. When omitted, provider+model come from settings defaults.
    #[serde(default)]
    pub model: Option<String>,
    /// Optional reasoning effort for the chosen model.
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    /// Optional permission mode: manual, `accept_edits`, auto.
    #[serde(default)]
    pub permissions: Option<String>,
    /// Optional agent kind: worker (default) or coordinator.
    #[serde(default)]
    pub kind: Option<String>,
}

/// Agent id argument.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AgentRefArgs {
    /// Agent id (uuid).
    pub agent: String,
}

/// `send_input` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SendInputArgs {
    /// Agent id (uuid).
    pub agent: String,
    /// Prompt text.
    pub text: String,
}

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
}

/// `update_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct UpdateTaskArgs {
    /// Task id (uuid).
    pub task: String,
    /// Workflow command: start, `submit_for_review`, approve, `request_changes`, block, unblock.
    pub command: String,
    /// Required when `command` is `request_changes` (1..=4000 characters after trim).
    #[serde(default)]
    pub comment: Option<String>,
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

/// `report_progress` / notes.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct NoteArgs {
    /// Progress note text.
    pub note: String,
}

/// `complete_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CompleteTaskArgs {
    /// Summary of the work done.
    pub summary: String,
    /// Optional files changed (informational).
    #[serde(default)]
    pub files_changed: Vec<String>,
    /// Optional learnings (informational).
    #[serde(default)]
    pub learnings: Vec<String>,
    /// Optional blockers (informational).
    #[serde(default)]
    pub blockers: Option<String>,
}

/// `ask_coordinator` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AskCoordinatorArgs {
    /// Question text.
    pub question: String,
    /// Optional extra context.
    #[serde(default)]
    pub context: Option<String>,
    /// When true, tool result notes that a blocking wait is not implemented yet.
    #[serde(default)]
    pub blocking: bool,
}

/// `update_project` arguments (caller's own project; omitted fields unchanged).
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct UpdateProjectArgs {
    /// New display name.
    #[serde(default)]
    pub name: Option<String>,
    /// New description; empty string clears it (max 140 characters).
    #[serde(default)]
    pub description: Option<String>,
    /// Emoji grapheme for an emoji icon (requires `icon_color`).
    #[serde(default)]
    pub icon_emoji: Option<String>,
    /// Palette colour for an emoji icon (requires `icon_emoji`).
    #[serde(default)]
    pub icon_color: Option<String>,
}

/// `set_project_isolation` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetProjectIsolationArgs {
    /// Isolation mode: `in_place` or `worktrees`.
    pub mode: String,
}

/// `get_agent_output` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetAgentOutputArgs {
    /// Agent id (uuid).
    pub agent: String,
    /// Last N timeline events (default 50, max 500).
    #[serde(default)]
    pub last_n: Option<u32>,
}

/// `set_permission_mode` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetPermissionModeArgs {
    /// Worker agent id (uuid).
    pub agent: String,
    /// Permission mode: manual, `accept_edits`, auto.
    pub mode: String,
}

/// `list_messages` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListMessagesArgs {
    /// Maximum number of messages (default 50, max 500).
    #[serde(default)]
    pub limit: Option<u32>,
}

/// `list_models` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListModelsArgs {
    /// Optional provider id; omit to list every known provider.
    #[serde(default)]
    pub provider: Option<String>,
    /// When true, refresh the catalog from the provider first.
    #[serde(default)]
    pub refresh: bool,
}

/// One side of project/global model defaults.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ModelChoiceArgs {
    /// Provider id.
    pub provider: String,
    /// Model id.
    pub model: String,
    /// Optional reasoning effort.
    #[serde(default)]
    pub reasoning_effort: Option<String>,
}

/// Coordinator and worker defaults for `set_project_models`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ModelDefaultsArgs {
    /// Coordinator default model.
    pub coordinator: ModelChoiceArgs,
    /// Worker default model.
    pub worker: ModelChoiceArgs,
}

/// `set_project_models` arguments (`defaults: null` clears the project override).
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetProjectModelsArgs {
    /// New project defaults, or null/omit to clear back to global.
    #[serde(default)]
    pub defaults: Option<ModelDefaultsArgs>,
}

/// `set_role_model` arguments (model required to set; `remove: true` clears the override).
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetRoleModelArgs {
    /// Role name.
    pub role: String,
    /// Provider id (required when setting a model).
    #[serde(default)]
    pub provider: Option<String>,
    /// Model id (required unless `remove` is true).
    #[serde(default)]
    pub model: Option<String>,
    /// Optional reasoning effort.
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    /// When true, remove the role override. Mutually exclusive with provider/model/effort.
    #[serde(default)]
    pub remove: bool,
}

/// One environment binding for `run_command`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct EnvVarArgs {
    /// Variable name.
    pub key: String,
    /// Variable value.
    pub value: String,
}

/// `run_command` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RunCommandArgs {
    /// Argument vector including the program.
    pub argv: Vec<String>,
    /// Absolute cwd inside the project or agent workspace.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Optional class: test, e2e, build, server, other.
    #[serde(default)]
    pub class: Option<String>,
    /// Wait mode: `notify` (default) or `detached`.
    #[serde(default)]
    pub wait: Option<String>,
    /// Extra environment bindings.
    #[serde(default)]
    pub env: Vec<EnvVarArgs>,
}

/// Command id argument.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CommandRefArgs {
    /// Command run id (uuid).
    pub id: String,
}

/// `command_output` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CommandOutputArgs {
    /// Command run id (uuid).
    pub id: String,
    /// Trailing lines to return (default 200).
    #[serde(default)]
    pub tail: Option<u32>,
}

/// `kill_command` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct KillCommandArgs {
    /// Command run id (uuid).
    pub id: String,
    /// Optional reason shown to the owning agent.
    #[serde(default)]
    pub reason: Option<String>,
}

/// `list_commands` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListCommandsArgs {
    /// Restrict to one agent (coordinator only; workers always see their own).
    #[serde(default)]
    pub agent: Option<String>,
    /// When true, include recently finished runs.
    #[serde(default)]
    pub finished: bool,
}

/// `set_command_limits` arguments (omitted fields keep current values).
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetCommandLimitsArgs {
    /// Max concurrent heavy commands.
    #[serde(default)]
    pub heavy_cap: Option<u32>,
    /// Min available RAM percent to start heavy work.
    #[serde(default)]
    pub min_ram_available_percent: Option<u8>,
    /// Max CPU percent to start heavy work.
    #[serde(default)]
    pub max_cpu_percent: Option<u8>,
    /// Used-RAM percent that triggers the act policy.
    #[serde(default)]
    pub act_ram_percent: Option<u8>,
    /// Memory act policy: `warn`, `ask`, or `auto`.
    #[serde(default)]
    pub memory_policy: Option<String>,
}

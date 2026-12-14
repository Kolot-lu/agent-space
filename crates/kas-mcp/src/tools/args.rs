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
    /// New description; empty string clears it.
    #[serde(default)]
    pub description: Option<String>,
    /// Emoji grapheme for an emoji icon (requires `icon_color`).
    #[serde(default)]
    pub icon_emoji: Option<String>,
    /// Palette colour for an emoji icon (requires `icon_emoji`).
    #[serde(default)]
    pub icon_color: Option<String>,
}

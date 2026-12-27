//! Project tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `report_progress` / notes.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct NoteArgs {
    /// Progress note text.
    pub note: String,
    /// Task id (uuid) the note is about. Defaults to your current task.
    #[serde(default)]
    pub task: Option<String>,
}

/// `complete_task` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CompleteTaskArgs {
    /// Summary of the work done.
    pub summary: String,
    /// Task id (uuid) to complete. Defaults to your current task.
    #[serde(default)]
    pub task: Option<String>,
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

/// `post_status` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct PostStatusArgs {
    /// Status line for the project feed.
    pub text: String,
}

/// `ask_coordinator` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AskCoordinatorArgs {
    /// Question text.
    pub question: String,
    /// Optional extra context.
    #[serde(default)]
    pub context: Option<String>,
    /// When true, wait for the answer before the tool returns.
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

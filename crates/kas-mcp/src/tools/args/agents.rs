//! Agents tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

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

/// `capture_preview_screenshot` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CapturePreviewArgs {
    /// Agent id (uuid).
    pub agent: String,
    /// Port of one of the agent's detected servers.
    pub port: u16,
    /// Page path starting with `/`; `/` when omitted.
    #[serde(default)]
    pub path: Option<String>,
}

/// `send_input` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SendInputArgs {
    /// Agent id (uuid).
    pub agent: String,
    /// Prompt text.
    pub text: String,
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

/// `set_agent_model` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetAgentModelArgs {
    /// Worker agent id (uuid).
    pub agent: String,
    /// Model id from `list_models` for the agent's provider.
    pub model: String,
    /// Reasoning effort that model lists in `list_models`; omit for the provider default.
    #[serde(default)]
    pub reasoning_effort: Option<String>,
}

/// `set_permission_mode` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetPermissionModeArgs {
    /// Worker agent id (uuid).
    pub agent: String,
    /// Permission mode: manual, `accept_edits`, auto.
    pub mode: String,
}

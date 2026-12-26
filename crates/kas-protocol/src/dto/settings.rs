//! Model settings and provider catalog DTOs on the wire.

use crate::dto::ModelChoice;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether a known provider can be used yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProviderAvailability {
    /// Installed support: can be checked, configured and launched.
    Available,
    /// Listed for users but not supported yet ("coming soon").
    Planned,
}

/// A provider the daemon can start sessions with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderInfo {
    /// Provider id string.
    pub id: String,
    /// Human-readable name for UI lists.
    pub display_name: String,
    /// Whether sessions accept an MCP endpoint (required for the coordinator).
    pub supports_mcp: bool,
    /// Whether this provider can be used yet.
    pub availability: ProviderAvailability,
    /// Native skills folder inside a worktree, when the provider loads skills from disk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub skills_dir: Option<String>,
}

/// One selectable model of a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelOption {
    /// Model id within the provider.
    pub id: String,
    /// Human-readable label; omit or null to show [`Self::id`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub display_name: Option<String>,
    /// Reasoning efforts this model accepts (string form); empty when unused.
    pub reasoning_efforts: Vec<String>,
    /// Context window size in tokens, when the provider reports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub context_window: Option<u64>,
}

/// Coordinator and worker model defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelDefaults {
    /// Default for coordinator agents.
    pub coordinator: ModelChoice,
    /// Default for worker agents.
    pub worker: ModelChoice,
}

/// A role name paired with its model override.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RoleModel {
    /// Role name.
    pub role: String,
    /// Model override for the role.
    pub model: ModelChoice,
}

/// Model settings snapshot for the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelSettings {
    /// Global coordinator/worker defaults.
    pub global: ModelDefaults,
    /// Project-level defaults when a project was requested and one is stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project: Option<ModelDefaults>,
    /// Role overrides for the requested project (empty when no project given).
    pub roles: Vec<RoleModel>,
    /// Last spawned model for the requested project, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_used: Option<ModelChoice>,
}

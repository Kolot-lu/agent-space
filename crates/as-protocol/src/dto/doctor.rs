//! Doctor report DTOs on the wire.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Status of one configured provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderCheck {
    /// Provider id string.
    pub provider: String,
    /// Whether the provider CLI/binary is installed.
    pub installed: bool,
    /// Reported version, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// Whether the user appears logged in, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub logged_in: Option<bool>,
    /// Detected problems.
    pub problems: Vec<String>,
    /// Suggested fix, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fix_hint: Option<String>,
}

/// Status of one required local tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ToolCheck {
    /// Tool name.
    pub name: String,
    /// Whether the tool is installed.
    pub installed: bool,
    /// Reported version, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// Suggested fix, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fix_hint: Option<String>,
}

/// Aggregated doctor report for the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DoctorReport {
    /// Provider checks.
    pub providers: Vec<ProviderCheck>,
    /// Tool checks.
    pub tools: Vec<ToolCheck>,
}

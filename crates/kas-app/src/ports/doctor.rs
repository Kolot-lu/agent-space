//! Structured doctor report used by the daemon CLI and the UI server.

use super::ProviderHealth;

/// Status of one required local tool (git, etc.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolHealth {
    /// Tool name.
    pub name: String,
    /// Whether the tool is installed / on PATH.
    pub installed: bool,
    /// Reported version string, if available.
    pub version: Option<String>,
    /// Optional hint for fixing the problems.
    pub fix_hint: Option<String>,
}

/// Aggregated provider and tool health for doctor checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    /// Provider installation / login checks.
    pub providers: Vec<ProviderHealth>,
    /// Local tool checks.
    pub tools: Vec<ToolHealth>,
}

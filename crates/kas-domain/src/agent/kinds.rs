//! Agent kind and permission-mode enums.

use serde::{Deserialize, Serialize};

/// Whether the agent coordinates work or executes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    /// Coordinates other agents and plans work.
    Coordinator,
    /// Executes assigned tasks.
    Worker,
}

/// How tool permission prompts are handled for the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionMode {
    /// Every permission requires an explicit answer.
    Manual,
    /// File edits are accepted automatically; other tools still ask.
    AcceptEdits,
    /// Tools run without interactive prompts.
    Auto,
}

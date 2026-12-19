//! Spawn payload on the wire.

use crate::dto::{AgentKind, ModelChoice, PermissionMode};
use crate::ids::TaskId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Parameters for spawning a new agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NewAgent {
    /// Agent name.
    pub name: String,
    /// Role name.
    pub role: String,
    /// Coordinator or worker.
    pub kind: AgentKind,
    /// Model selection.
    pub model: ModelChoice,
    /// Permission handling mode.
    pub permission_mode: PermissionMode,
    /// Optional task to assign on spawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<TaskId>,
}

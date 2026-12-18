//! Provider limit timer DTOs on the wire.

use crate::ids::{AgentId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One active provider limit and the agents waiting on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LimitState {
    /// Provider id whose account is limited.
    pub provider: String,
    /// Human-readable provider label from the catalog.
    pub provider_name: String,
    /// Limit kind `snake_case` name (`window_5h`, `weekly`, `rate_limit`, `unknown`).
    pub kind: String,
    /// Known reset time as Unix milliseconds, when the provider reported one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub resets_at: Option<UnixMillis>,
    /// Next probe / check time as Unix milliseconds.
    pub next_check_at: UnixMillis,
    /// Waiting agent ids in arrival order (oldest first).
    pub agents: Vec<AgentId>,
}

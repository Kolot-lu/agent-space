//! How the running daemon was started, shown by the UI's background-service status.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Who started the daemon process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DaemonStartedBy {
    /// The desktop app started it; the app may stop it.
    App,
    /// A service unit (`kas service install`) supervises it; the app never stops it.
    Service,
    /// Someone ran `kas serve` by hand.
    Manual,
}

/// Work a shutdown would stop or lose, as the daemon counts it: what keeps an app-started
/// daemon from exiting on its own and what the app's quit question lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PendingWork {
    /// Agents starting, running a turn, waiting on a permission or pausing.
    pub working_agents: u32,
    /// Agents waiting in the start queue.
    pub queued_starts: u32,
    /// Agents waiting for a provider limit to reset (they resume on a timer).
    pub waiting_for_limit: u32,
    /// Running and queued commands.
    pub commands: u32,
    /// Active merges (queued, preparing, testing or merging).
    pub merges: u32,
    /// A daemon update waits for agents or is being installed (backup, swap, restart).
    pub updating: bool,
}

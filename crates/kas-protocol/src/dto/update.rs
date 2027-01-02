//! Daemon self-update on the wire: status, settings and the last result.

use crate::ids::AgentId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where the update life cycle stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UpdatePhase {
    /// Nothing to do.
    Idle,
    /// Asking the release feed.
    Checking,
    /// A newer version exists but is not downloaded.
    Available,
    /// The archive is being downloaded and staged.
    Downloading,
    /// Staged and ready to apply.
    Ready,
    /// Waiting for running turns to finish before the swap.
    Draining,
    /// Backup, swap and restart in progress.
    Applying,
}

/// What kind of reason keeps a daemon from installing updates itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CannotInstall {
    /// A build from source, not a release.
    DevBuild,
    /// The folder of the program does not accept new files.
    ReadOnly,
    /// Updates are switched off for this instance.
    Disabled,
    /// Any other reason.
    Other,
}

/// How an available update gets installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum InstallMode {
    /// Only on an explicit apply.
    Manual,
    /// Once no agent has been busy for two minutes.
    WhenIdle,
}

/// User-facing update settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateSettings {
    /// Check for updates automatically.
    pub check: bool,
    /// Install mode.
    pub install: InstallMode,
}

/// Download progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateProgress {
    /// Bytes received so far.
    pub done_bytes: u64,
    /// Expected total bytes.
    pub total_bytes: u64,
}

/// How an update attempt ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UpdateOutcome {
    /// The new version ran healthy.
    Applied,
    /// The previous version was restored.
    RolledBack {
        /// Why.
        reason: String,
    },
    /// Download or verification failed; nothing was installed.
    Failed {
        /// Why.
        reason: String,
    },
}

/// The last finished update attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateResult {
    /// Version before the attempt.
    pub from: String,
    /// Version the attempt targeted.
    pub to: String,
    /// What happened.
    pub outcome: UpdateOutcome,
    /// Unix seconds.
    pub at: i64,
    /// Agents that were running before the restart and stayed stopped after it.
    pub not_resumed: Vec<AgentId>,
}

/// Everything the UI shows about updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateStatus {
    /// Running version.
    pub current: String,
    /// Life-cycle phase.
    pub phase: UpdatePhase,
    /// Offered version, when there is one.
    pub available: Option<String>,
    /// Download progress while `phase` is `downloading`.
    pub progress: Option<UpdateProgress>,
    /// Whether this build may install updates.
    pub can_install: bool,
    /// Why not, when `can_install` is false.
    pub cannot_install_reason: Option<String>,
    /// What kind of reason that is; absent from daemons that do not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cannot_install: Option<CannotInstall>,
    /// Busy agents while `phase` is `draining`.
    pub waiting_for: Vec<AgentId>,
    /// Unix seconds of the last completed check.
    pub last_check_at: Option<i64>,
    /// The last finished attempt.
    pub last_result: Option<UpdateResult>,
    /// Current settings.
    pub settings: UpdateSettings,
    /// Last failure of a step that did not end the attempt (aborted apply, failed download).
    /// Absent on daemons that predate the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
}

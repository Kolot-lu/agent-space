//! Status types of the update life cycle (mirrored one-to-one by the wire types).

use crate::ports::{CannotInstall, UpdateSettings};
use kas_domain::AgentId;

/// Where the update life cycle stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Download progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateProgress {
    /// Bytes received so far.
    pub done_bytes: u64,
    /// Expected total bytes.
    pub total_bytes: u64,
}

/// How an update attempt ended.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// The last finished update attempt, shown by the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateResult {
    /// Version before the attempt.
    pub from: String,
    /// Version the attempt targeted.
    pub to: String,
    /// What happened.
    pub outcome: UpdateOutcome,
    /// Unix seconds.
    pub at: i64,
    /// Listed agents that stayed stopped after the restart.
    pub not_resumed: Vec<AgentId>,
}

/// Everything the UI shows about updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateStatus {
    /// Running version.
    pub current: String,
    /// Life-cycle phase.
    pub phase: UpdatePhase,
    /// Offered version, when there is one.
    pub available: Option<String>,
    /// Download progress while [`UpdatePhase::Downloading`].
    pub progress: Option<UpdateProgress>,
    /// Whether this build may install updates.
    pub can_install: bool,
    /// Why not, when `can_install` is false.
    pub cannot_install_reason: Option<String>,
    /// What kind of reason that is, when `can_install` is false.
    pub cannot_install: Option<CannotInstall>,
    /// Busy agents while [`UpdatePhase::Draining`].
    pub waiting_for: Vec<AgentId>,
    /// Unix seconds of the last completed check.
    pub last_check_at: Option<i64>,
    /// The last finished attempt.
    pub last_result: Option<UpdateResult>,
    /// Current settings.
    pub settings: UpdateSettings,
    /// Last failure of a step that did not end the attempt (aborted apply, failed download).
    pub error: Option<String>,
}

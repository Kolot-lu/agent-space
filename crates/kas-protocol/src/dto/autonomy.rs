//! Autonomy policy, stop reasons and run state on the wire.

use crate::ids::{PermissionRequestId, PhaseId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How far the coordinator may continue without asking the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyMode {
    /// Coordinator proposes the next task; the user approves.
    Manual,
    /// Continue within the current phase; ask at phase end.
    Semi,
    /// Run until the goal or a stop condition.
    Auto,
}

/// Optional token and wall-time caps for one autonomy run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct Budget {
    /// Tokens of all project agents since the run started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub max_tokens: Option<u64>,
    /// Wall time since the run started, in minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub max_minutes: Option<u32>,
}

/// Per-project autonomy settings on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AutonomyPolicy {
    /// Selected autonomy mode.
    pub mode: AutonomyMode,
    /// Failures of the same task allowed before stopping.
    pub max_consecutive_failures: u8,
    /// Token and time caps.
    pub budget: Budget,
}

/// Why autonomy stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutonomyStopReason {
    /// Token budget exhausted.
    BudgetTokens {
        /// Tokens used since the run started.
        used: u64,
        /// Configured token cap.
        limit: u64,
    },
    /// Time budget exhausted.
    BudgetTime {
        /// Minutes elapsed since the run started.
        minutes: u32,
    },
    /// The same task failed, crashed, blocked or was sent back too many times.
    RepeatedFailures {
        /// Task that hit the failure limit.
        task: TaskId,
        /// Consecutive failure count.
        count: u8,
    },
    /// The coordinator may not answer this permission request.
    UnanswerablePermission {
        /// Request that could not be answered.
        request: PermissionRequestId,
    },
    /// Semi mode reached the end of the current phase.
    PhaseFinished {
        /// Phase that finished.
        phase: PhaseId,
    },
    /// Every plan task is done.
    PlanFinished,
    /// The user paused autonomy.
    UserPaused,
}

/// Whether autonomy is running or stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutonomyState {
    /// Autonomy is running; `since` is the run start.
    Running {
        /// When this run started.
        since: UnixMillis,
    },
    /// Autonomy stopped for `reason` at `at`.
    Stopped {
        /// Why the run stopped.
        reason: AutonomyStopReason,
        /// When the run stopped.
        at: UnixMillis,
    },
}

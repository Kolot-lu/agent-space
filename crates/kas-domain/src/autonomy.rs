//! Autonomy policy types. Behaviour lives in the application service.

use crate::{PermissionRequestId, PhaseId, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// How far the coordinator may continue without asking the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyMode {
    /// Coordinator proposes the next task; the user approves.
    #[default]
    Manual,
    /// Continue within the current phase; ask at phase end.
    Semi,
    /// Run until the goal or a stop condition.
    Auto,
}

/// Optional token and wall-time caps for one autonomy run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Budget {
    /// Tokens of all project agents since the run started.
    pub max_tokens: Option<u64>,
    /// Wall time since the run started, in minutes.
    pub max_minutes: Option<u32>,
}

/// Per-project autonomy settings. Fields are private; constructors validate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutonomyPolicy {
    mode: AutonomyMode,
    max_consecutive_failures: u8,
    budget: Budget,
}

impl AutonomyPolicy {
    /// Default policy: Manual mode, three consecutive failures, no budget caps.
    #[must_use]
    pub fn new_default() -> Self {
        Self {
            mode: AutonomyMode::Manual,
            max_consecutive_failures: 3,
            budget: Budget::default(),
        }
    }

    /// Builds a policy after validating the consecutive-failure limit.
    ///
    /// # Errors
    /// Returns [`crate::DomainError::Invalid`] when `max_consecutive_failures` is not in `1..=10`.
    pub fn new(
        mode: AutonomyMode,
        max_consecutive_failures: u8,
        budget: Budget,
    ) -> Result<Self, crate::DomainError> {
        if !(1..=10).contains(&max_consecutive_failures) {
            return Err(crate::DomainError::Invalid {
                field: "max_consecutive_failures",
                reason: "must be between 1 and 10",
            });
        }
        Ok(Self {
            mode,
            max_consecutive_failures,
            budget,
        })
    }

    /// Selected autonomy mode.
    #[must_use]
    pub const fn mode(&self) -> AutonomyMode {
        self.mode
    }

    /// Failures of the same task allowed before stopping.
    #[must_use]
    pub const fn max_consecutive_failures(&self) -> u8 {
        self.max_consecutive_failures
    }

    /// Token and time caps.
    #[must_use]
    pub const fn budget(&self) -> Budget {
        self.budget
    }
}

impl Default for AutonomyPolicy {
    fn default() -> Self {
        Self::new_default()
    }
}

/// Why autonomy stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyState {
    /// Autonomy is running; `since` is the run start.
    Running {
        /// When this run started.
        since: OffsetDateTime,
    },
    /// Autonomy stopped for `reason` at `at`.
    Stopped {
        /// Why the run stopped.
        reason: StopReason,
        /// When the run stopped.
        at: OffsetDateTime,
    },
}

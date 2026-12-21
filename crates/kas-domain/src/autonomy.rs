//! Autonomy policy, stop reasons and state transitions.

use crate::{ModelChoice, PermissionRequestId, PhaseId, TaskId};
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

/// Optional reviewer agent for completed tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ReviewerPolicy {
    enabled: bool,
    choice: Option<ModelChoice>,
}

impl ReviewerPolicy {
    /// Reviewer off, no model choice.
    #[must_use]
    pub const fn disabled() -> Self {
        Self {
            enabled: false,
            choice: None,
        }
    }

    /// Builds a reviewer policy.
    #[must_use]
    pub const fn new(enabled: bool, choice: Option<ModelChoice>) -> Self {
        Self { enabled, choice }
    }

    /// Whether the reviewer runs on completed tasks.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// Chosen reviewer model; `None` means suggestion.
    #[must_use]
    pub fn choice(&self) -> Option<&ModelChoice> {
        self.choice.as_ref()
    }
}

/// Per-project autonomy settings. Fields are private; constructors validate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutonomyPolicy {
    mode: AutonomyMode,
    max_consecutive_failures: u8,
    budget: Budget,
    #[serde(default)]
    reviewer: ReviewerPolicy,
}

impl AutonomyPolicy {
    /// Default policy: Manual mode, three consecutive failures, no budget caps.
    #[must_use]
    pub fn new_default() -> Self {
        Self {
            mode: AutonomyMode::Manual,
            max_consecutive_failures: 3,
            budget: Budget::default(),
            reviewer: ReviewerPolicy::disabled(),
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
            reviewer: ReviewerPolicy::disabled(),
        })
    }

    /// Reviewer agent settings.
    #[must_use]
    pub fn reviewer(&self) -> &ReviewerPolicy {
        &self.reviewer
    }

    /// Returns this policy with `reviewer` replaced.
    #[must_use]
    pub fn with_reviewer(mut self, reviewer: ReviewerPolicy) -> Self {
        self.reviewer = reviewer;
        self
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

impl StopReason {
    /// Short feed and note text for this stop.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::BudgetTokens { used, limit } => {
                format!(
                    "budget: {} of {} tokens",
                    format_token_count(*used),
                    format_token_count(*limit)
                )
            }
            Self::BudgetTime { minutes } => format!("budget: {minutes} minutes"),
            Self::RepeatedFailures { task, count } => {
                format!("task {task} failed {count} times")
            }
            Self::UnanswerablePermission { request } => {
                format!("unanswerable permission {request}")
            }
            Self::PhaseFinished { phase } => format!("phase {phase} finished"),
            Self::PlanFinished => "plan finished".to_owned(),
            Self::UserPaused => "user paused".to_owned(),
        }
    }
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

impl AutonomyState {
    /// Starts a run at `since`.
    #[must_use]
    pub const fn running(since: OffsetDateTime) -> Self {
        Self::Running { since }
    }

    /// Whether this run is still going.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        matches!(self, Self::Running { .. })
    }

    /// Whether autonomy is stopped.
    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        matches!(self, Self::Stopped { .. })
    }

    /// Run start when running; `None` when stopped.
    #[must_use]
    pub const fn since(&self) -> Option<OffsetDateTime> {
        match self {
            Self::Running { since } => Some(*since),
            Self::Stopped { .. } => None,
        }
    }

    /// Stops a running state. An already stopped state is left unchanged.
    #[must_use]
    pub fn stop(&self, reason: StopReason, at: OffsetDateTime) -> Self {
        if self.is_stopped() {
            return self.clone();
        }
        Self::Stopped { reason, at }
    }

    /// Starts a new run at `at`, clearing any previous stop.
    #[must_use]
    pub const fn resume(&self, at: OffsetDateTime) -> Self {
        Self::Running { since: at }
    }
}

/// Formats a token count with an `M` suffix from one million.
#[must_use]
pub fn format_token_count(tokens: u64) -> String {
    if tokens < 1_000_000 {
        return tokens.to_string();
    }
    let whole = tokens / 1_000_000;
    let tenth = (tokens % 1_000_000) / 100_000;
    if tenth == 0 {
        format!("{whole}M")
    } else {
        format!("{whole}.{tenth}M")
    }
}

#[cfg(test)]
#[path = "autonomy_tests.rs"]
mod tests;

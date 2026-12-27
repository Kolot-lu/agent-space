//! Wait, reuse and loop-guard limits for questions.

use std::time::Duration;

/// Defaults and per-test overrides for [`super::QuestionService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionPolicy {
    /// How long a blocking `ask` waits for an answer.
    pub wait: Duration,
    /// Maximum open or escalated questions per worker.
    pub max_open_per_worker: u32,
    /// How far back a previous answer with the same fingerprint is reused.
    pub previous_window: Duration,
    /// Maximum open questions the coordinator has before the user.
    pub max_open_user: u32,
    /// How long the user's answer is returned to the same question instead of asking again.
    pub user_reuse_window: Duration,
}

impl Default for QuestionPolicy {
    fn default() -> Self {
        Self {
            wait: Duration::from_mins(10),
            max_open_per_worker: 3,
            previous_window: Duration::from_hours(720),
            max_open_user: 12,
            user_reuse_window: Duration::from_hours(168),
        }
    }
}

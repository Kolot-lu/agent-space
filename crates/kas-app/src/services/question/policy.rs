//! Wait and loop-guard limits for coordinator questions.

use std::time::Duration;

/// Defaults and per-test overrides for [`super::QuestionService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionPolicy {
    /// How long a blocking `ask` waits for an answer.
    pub wait: Duration,
    /// Maximum open or escalated questions per worker.
    pub max_open_per_worker: u32,
    /// Window used to treat a repeated open question as the same ticket.
    pub repeat_window: Duration,
    /// How far back a previous answer with the same fingerprint is reused.
    pub previous_window: Duration,
}

impl Default for QuestionPolicy {
    fn default() -> Self {
        Self {
            wait: Duration::from_mins(10),
            max_open_per_worker: 3,
            repeat_window: Duration::from_hours(24),
            previous_window: Duration::from_hours(720),
        }
    }
}

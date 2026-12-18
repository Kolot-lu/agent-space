//! Persisted provider limit timers for auto-resume.

use crate::AppResult;
use kas_domain::{AgentId, LimitKind, ProviderId};
use time::OffsetDateTime;

/// One active provider limit and the agents waiting on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitState {
    /// Provider whose account is limited.
    pub provider: ProviderId,
    /// Classified limit kind.
    pub kind: LimitKind,
    /// Known reset instant, when the provider reported one.
    pub resets_at: Option<OffsetDateTime>,
    /// Next probe / check time.
    pub next_check_at: OffsetDateTime,
    /// Backoff attempt counter (0 before the first failed probe).
    pub attempt: u32,
    /// Waiting agents in arrival order (oldest first).
    pub agents: Vec<AgentId>,
}

/// Persistence for per-provider limit timers.
#[async_trait::async_trait]
pub trait LimitTimerRepo: Send + Sync {
    /// Lists every stored timer.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(&self) -> AppResult<Vec<LimitState>>;

    /// Loads the timer for `provider`, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, provider: &ProviderId) -> AppResult<Option<LimitState>>;

    /// Upserts a timer keyed by [`LimitState::provider`].
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, state: &LimitState) -> AppResult<()>;

    /// Deletes the timer for `provider` (no-op when missing).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn delete(&self, provider: &ProviderId) -> AppResult<()>;
}

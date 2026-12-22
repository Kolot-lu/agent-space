//! Scriptable [`UserPresence`] for tests.

use crate::ports::{UserPresence, UserPresenceOutcome};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use std::sync::Mutex;

/// In-memory presence check driven by a scripted outcome.
pub struct FakeUserPresence {
    outcome: Mutex<UserPresenceOutcome>,
    fail: Mutex<bool>,
}

impl FakeUserPresence {
    /// Always allows.
    #[must_use]
    pub fn allow() -> Self {
        Self::new(UserPresenceOutcome::Allowed)
    }

    /// Always refuses.
    #[must_use]
    pub fn refuse() -> Self {
        Self::new(UserPresenceOutcome::Refused)
    }

    /// Reports that no presence method exists.
    #[must_use]
    pub fn unavailable() -> Self {
        Self::new(UserPresenceOutcome::Unavailable)
    }

    fn new(outcome: UserPresenceOutcome) -> Self {
        Self {
            outcome: Mutex::new(outcome),
            fail: Mutex::new(false),
        }
    }

    /// Next confirmations return `outcome`.
    pub fn set(&self, outcome: UserPresenceOutcome) {
        *lock(&self.outcome) = outcome;
    }

    /// Next confirmation returns a runtime error.
    pub fn fail_next(&self) {
        *lock(&self.fail) = true;
    }
}

#[async_trait::async_trait]
impl UserPresence for FakeUserPresence {
    async fn confirm(&self, _reason: &str) -> AppResult<UserPresenceOutcome> {
        if std::mem::take(&mut *lock(&self.fail)) {
            return Err(AppError::Runtime("presence prompt failed".into()));
        }
        Ok(*lock(&self.outcome))
    }
}

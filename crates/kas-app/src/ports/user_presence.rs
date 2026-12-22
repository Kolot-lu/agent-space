//! OS user-presence check before a secret value may leave the daemon.

use crate::AppResult;

/// Confirms the person at the machine is present (password, Touch ID, Hello).
///
/// When no presence method exists the implementation must return
/// [`UserPresenceOutcome::Unavailable`], never [`UserPresenceOutcome::Allowed`].
#[async_trait::async_trait]
pub trait UserPresence: Send + Sync {
    /// Prompts for user presence with `reason` shown on the OS dialog.
    ///
    /// # Errors
    /// Returns runtime failures from the OS prompt itself.
    async fn confirm(&self, reason: &str) -> AppResult<UserPresenceOutcome>;
}

/// Result of [`UserPresence::confirm`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserPresenceOutcome {
    /// The user authenticated.
    Allowed,
    /// The user cancelled or failed the prompt.
    Refused,
    /// This machine has no presence method (headless Linux, a VPS).
    Unavailable,
}

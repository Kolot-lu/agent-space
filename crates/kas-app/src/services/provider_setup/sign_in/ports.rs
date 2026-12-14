//! Auth port bundle and sign-in timing defaults.

use crate::ports::{ProviderAuth, UrlOpener};
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_POLL: Duration = Duration::from_secs(2);
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);

/// Timing knobs for sign-in polling (tests override).
#[derive(Debug, Clone, Copy)]
pub(crate) struct SignInTiming {
    pub(crate) poll: Duration,
    pub(crate) timeout: Duration,
}

impl Default for SignInTiming {
    fn default() -> Self {
        Self {
            poll: DEFAULT_POLL,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

/// Auth + opener ports injected into [`crate::ProviderSetupService`].
pub struct ProviderAuthPorts {
    /// Provider CLI login / logout.
    pub auth: Arc<dyn ProviderAuth>,
    /// Opens allowlisted login URLs.
    pub opener: Arc<dyn UrlOpener>,
}

impl ProviderAuthPorts {
    /// Builds ports from concrete adapters.
    #[must_use]
    pub fn new(auth: Arc<dyn ProviderAuth>, opener: Arc<dyn UrlOpener>) -> Self {
        Self { auth, opener }
    }
}

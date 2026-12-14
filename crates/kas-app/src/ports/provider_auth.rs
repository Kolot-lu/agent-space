//! Ports for provider CLI login / logout and opening a browser URL.

use crate::AppResult;
use crate::ports::CancelFlag;
use kas_domain::ProviderId;
use std::path::Path;

/// Result of starting a provider login process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInStart {
    /// Login URL when the CLI printed one. [`None`] when the CLI opened the browser itself.
    pub login_url: Option<String>,
}

/// Starts and stops provider CLI authentication flows.
///
/// CLI flags and argv live in the provider adapter. Callers must never log full CLI output —
/// only an extracted URL may leave this port.
#[async_trait::async_trait]
pub trait ProviderAuth: Send + Sync {
    /// Starts the provider's login with `binary`.
    ///
    /// Returns as soon as a login URL is known (or the CLI reports it opened the browser).
    /// The login process keeps running until `cancel` is set or the process exits.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Provider`] when the CLI cannot produce a URL (for example
    /// Claude without a TTY), or other provider/runtime failures.
    async fn start_sign_in(
        &self,
        provider: &ProviderId,
        binary: &Path,
        cancel: CancelFlag,
    ) -> AppResult<SignInStart>;

    /// Runs the CLI logout ("Sign out everywhere").
    ///
    /// # Errors
    /// Returns provider or runtime failures from the logout command.
    async fn sign_out_everywhere(&self, provider: &ProviderId, binary: &Path) -> AppResult<()>;

    /// Whether `url` is an allowed https login address for `provider`.
    #[must_use]
    fn allows_sign_in_url(&self, provider: &ProviderId, url: &str) -> bool;
}

/// Opens a URL in the user's default browser (or equivalent OS handler).
pub trait UrlOpener: Send + Sync {
    /// Opens `url` with the platform handler (`open` / `xdg-open` / `start`).
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when the opener process cannot be started.
    fn open(&self, url: &str) -> AppResult<()>;
}

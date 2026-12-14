//! Fills a [`LaunchSpec`] with provider process details before spawn.

use crate::AppResult;
use crate::ports::LaunchSpec;

/// Resolves the provider binary and injects secrets into a launch spec.
///
/// The connector reads the spec; it does not look up keychain entries itself.
#[async_trait::async_trait]
pub trait LaunchPrep: Send + Sync {
    /// Updates `spec` with a binary override and extra environment variables.
    ///
    /// # Errors
    /// Returns storage or keychain failures.
    async fn prepare(&self, spec: &mut LaunchSpec) -> AppResult<()>;
}

/// Leaves the launch spec unchanged.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopLaunchPrep;

#[async_trait::async_trait]
impl LaunchPrep for NoopLaunchPrep {
    async fn prepare(&self, _spec: &mut LaunchSpec) -> AppResult<()> {
        Ok(())
    }
}

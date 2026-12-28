//! Resolves download plans for app-managed provider installs.

mod claude;
mod cursor;
mod gpg;
mod platform;

use kas_app::{AppError, AppResult, ArtifactFetcher, InstallPlan, InstallPlanner};
use kas_domain::ProviderId;
use std::sync::Arc;

pub use cursor::extract_cursor_agent_url;
pub use platform::{HostPlatform, host_platform};

/// [`InstallPlanner`] that builds Claude and Cursor plans over an [`ArtifactFetcher`].
pub struct ProviderInstallPlanner {
    fetcher: Arc<dyn ArtifactFetcher>,
    platform: HostPlatform,
}

impl ProviderInstallPlanner {
    /// Production planner for the current host platform.
    #[must_use]
    pub fn new(fetcher: Arc<dyn ArtifactFetcher>) -> Self {
        Self {
            fetcher,
            platform: host_platform(),
        }
    }

    /// Planner pinned to a platform (tests).
    #[must_use]
    pub fn with_platform(fetcher: Arc<dyn ArtifactFetcher>, platform: HostPlatform) -> Self {
        Self { fetcher, platform }
    }
}

#[async_trait::async_trait]
impl InstallPlanner for ProviderInstallPlanner {
    async fn adapter(&self, provider: &ProviderId) -> AppResult<InstallPlan> {
        match provider.as_str() {
            "claude" => claude::plan_adapter(self.fetcher.as_ref(), self.platform).await,
            other => Err(AppError::Validation(format!(
                "no adapter to download for `{other}`"
            ))),
        }
    }

    async fn latest(&self, provider: &ProviderId) -> AppResult<InstallPlan> {
        match provider.as_str() {
            "claude" => claude::plan_latest(self.fetcher.as_ref(), self.platform).await,
            "cursor" => cursor::plan_latest(self.fetcher.as_ref(), self.platform).await,
            other => Err(AppError::Validation(format!(
                "no install plan for provider `{other}`"
            ))),
        }
    }
}

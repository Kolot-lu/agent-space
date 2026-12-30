//! [`ScreenshotTaker`] over the installed Chrome, Chromium or Edge in headless mode.

mod chrome;
mod lookup;

use kas_app::{AppError, AppResult, PreviewRepo, ScreenshotTaker};
use lookup::{Env, Platform};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Takes screenshots with a headless browser found on this machine. The browser path set in
/// Preview settings is read on every capture and wins over the lookup.
pub struct ChromeScreenshotTaker {
    settings: Arc<dyn PreviewRepo>,
    timeout: Duration,
}

impl ChromeScreenshotTaker {
    /// Builds the adapter; `settings` supplies the optional browser path.
    #[must_use]
    pub fn new(settings: Arc<dyn PreviewRepo>) -> Self {
        Self {
            settings,
            timeout: chrome::TIMEOUT,
        }
    }

    /// Waits up to `timeout` for the browser to finish one shot instead of the default; for slow
    /// machines and busy test runs.
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

fn is_file(path: &Path) -> bool {
    path.is_file()
}

#[async_trait::async_trait]
impl ScreenshotTaker for ChromeScreenshotTaker {
    async fn capture(&self, url: &str, size: (u32, u32), wait_ms: u32) -> AppResult<Vec<u8>> {
        let configured = self.settings.browser_path().await?;
        let browser = self
            .browser(configured.as_deref())
            .ok_or_else(|| AppError::Validation("No Chrome, Chromium or Edge found.".to_owned()))?;
        let scratch = chrome::Scratch::create()?;
        let args = chrome::args(url, size, wait_ms, &scratch.profile(), &scratch.shot());
        chrome::run(&browser, &args, &scratch.shot(), self.timeout).await
    }

    fn browser(&self, override_path: Option<&str>) -> Option<PathBuf> {
        let candidates = lookup::candidates(Platform::current(), &Env::from_process());
        lookup::find(override_path, &candidates, &is_file)
    }
}

#[cfg(test)]
mod tests;

//! In-memory [`PreviewRepo`](crate::ports::PreviewRepo).

use crate::AppResult;
use crate::ports::{PreviewRepo, ScreenshotLink};
use crate::testing::util::lock;
use kas_domain::{AgentId, AttachmentId};
use std::sync::Mutex;

#[derive(Default)]
struct State {
    links: Vec<ScreenshotLink>,
    browser: Option<String>,
}

/// In-memory Preview screenshots and settings.
#[derive(Default)]
pub struct InMemoryPreviewRepo {
    state: Mutex<State>,
}

impl InMemoryPreviewRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The saved links, in save order.
    #[must_use]
    pub fn links(&self) -> Vec<ScreenshotLink> {
        lock(&self.state).links.clone()
    }
}

#[async_trait::async_trait]
impl PreviewRepo for InMemoryPreviewRepo {
    async fn save_screenshot(&self, link: &ScreenshotLink) -> AppResult<()> {
        let mut state = lock(&self.state);
        state
            .links
            .retain(|existing| existing.attachment != link.attachment);
        state.links.push(link.clone());
        Ok(())
    }

    async fn list_screenshots(&self, agent: AgentId, limit: usize) -> AppResult<Vec<AttachmentId>> {
        let mut links: Vec<ScreenshotLink> = lock(&self.state)
            .links
            .iter()
            .filter(|link| link.agent == agent)
            .cloned()
            .collect();
        links.sort_by_key(|link| std::cmp::Reverse((link.created_at, link.attachment)));
        Ok(links
            .into_iter()
            .take(limit)
            .map(|link| link.attachment)
            .collect())
    }

    async fn browser_path(&self) -> AppResult<Option<String>> {
        Ok(lock(&self.state).browser.clone())
    }

    async fn set_browser_path(&self, path: Option<String>) -> AppResult<()> {
        lock(&self.state).browser = path;
        Ok(())
    }
}

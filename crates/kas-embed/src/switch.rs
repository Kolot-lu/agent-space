//! Embedder wrapper that stays silent until the user turns semantic search on.

use crate::LocalEmbedder;
use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
use kas_app::{AppError, AppResult};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;
use tokio::sync::futures::Notified;

/// [`Embedder`] that reports [`EmbedderStatus::Disabled`] until switched on.
///
/// Turning the switch on does not download a model; the first [`Embedder::embed`] does.
pub struct SwitchableEmbedder {
    inner: Arc<dyn Embedder>,
    local: Option<Arc<LocalEmbedder>>,
    enabled: AtomicBool,
    changed: Notify,
}

impl SwitchableEmbedder {
    /// Wraps `inner`. `enabled` is the persisted user choice.
    #[must_use]
    pub fn new(inner: Arc<dyn Embedder>, enabled: bool) -> Self {
        Self {
            inner,
            local: None,
            enabled: AtomicBool::new(enabled),
            changed: Notify::new(),
        }
    }

    /// Wraps a local model so the embed job can apply the governor thread count.
    #[must_use]
    pub fn from_local(local: Arc<LocalEmbedder>, enabled: bool) -> Self {
        Self {
            inner: Arc::clone(&local) as Arc<dyn Embedder>,
            local: Some(local),
            enabled: AtomicBool::new(enabled),
            changed: Notify::new(),
        }
    }

    /// Forwards `threads` to a wrapped [`LocalEmbedder`]. No-op for other inner embedders.
    pub fn set_threads(&self, threads: u16) {
        if let Some(local) = &self.local {
            local.set_threads(usize::from(threads));
        }
    }

    /// Drops a wrapped local model after its idle period. No-op for other inner embedders.
    pub fn release_if_idle(&self) {
        if let Some(local) = &self.local {
            local.release_if_idle();
        }
    }

    /// Drops a wrapped local model now. No-op for other inner embedders.
    pub fn release(&self) {
        if let Some(local) = &self.local {
            local.release();
        }
    }

    /// Forwards download samples from a wrapped [`LocalEmbedder`]. No-op otherwise.
    pub fn set_progress_hook(&self, hook: crate::LocalDownloadProgress) {
        if let Some(local) = &self.local {
            local.set_progress_hook(hook);
        }
    }

    /// Loads a wrapped local model. No-op for other inner embedders.
    ///
    /// # Errors
    /// Returns when the download or ONNX session cannot start.
    pub async fn prepare(&self) -> kas_app::AppResult<()> {
        if !self.is_enabled() {
            return Ok(());
        }
        if let Some(local) = &self.local {
            local.prepare().await?;
        }
        Ok(())
    }

    /// Turns semantic search on or off. Does not load or download the inner model.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::SeqCst);
        self.changed.notify_one();
    }

    /// Whether semantic search is currently on. Never on where there is no local model,
    /// whatever was saved.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.available() && self.enabled.load(Ordering::SeqCst)
    }

    fn available(&self) -> bool {
        self.local.as_ref().is_none_or(|local| local.is_available())
    }

    /// Future that completes the next time [`Self::set_enabled`] is called.
    pub fn notified(&self) -> Notified<'_> {
        self.changed.notified()
    }

    /// Whether a wrapped local model is currently held in memory.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.local.as_ref().is_some_and(|local| local.is_loaded())
    }
}

#[async_trait::async_trait]
impl Embedder for SwitchableEmbedder {
    fn model(&self) -> EmbedModel {
        self.inner.model()
    }

    async fn status(&self) -> EmbedderStatus {
        if !self.available() {
            EmbedderStatus::Unavailable
        } else if self.is_enabled() {
            self.inner.status().await
        } else {
            EmbedderStatus::Disabled
        }
    }

    async fn embed(&self, texts: &[String], mode: EmbedMode) -> AppResult<Vec<Vec<f32>>> {
        if !self.is_enabled() {
            return Err(AppError::Provider("semantic search is off".into()));
        }
        self.inner.embed(texts, mode).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::SwitchableEmbedder;
    use crate::{LocalEmbedder, LocalEmbedderConfig, LocalModel};
    use kas_app::AppError;
    use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Probe {
        embeds: AtomicUsize,
        statuses: AtomicUsize,
    }

    impl Probe {
        fn new() -> Self {
            Self {
                embeds: AtomicUsize::new(0),
                statuses: AtomicUsize::new(0),
            }
        }
    }

    #[async_trait::async_trait]
    impl Embedder for Probe {
        fn model(&self) -> EmbedModel {
            EmbedModel {
                id: "probe".into(),
                dim: 2,
            }
        }

        async fn status(&self) -> EmbedderStatus {
            self.statuses.fetch_add(1, Ordering::SeqCst);
            EmbedderStatus::Ready
        }

        async fn embed(
            &self,
            texts: &[String],
            _mode: EmbedMode,
        ) -> kas_app::AppResult<Vec<Vec<f32>>> {
            self.embeds.fetch_add(1, Ordering::SeqCst);
            Ok(texts.iter().map(|_| vec![1.0, 0.0]).collect())
        }
    }

    #[tokio::test]
    async fn off_reports_disabled_and_skips_inner_embed() {
        let probe = Arc::new(Probe::new());
        let switch = SwitchableEmbedder::new(Arc::clone(&probe) as Arc<dyn Embedder>, false);
        assert_eq!(switch.status().await, EmbedderStatus::Disabled);
        let err = switch
            .embed(&["hello".into()], EmbedMode::Document)
            .await
            .expect_err("off");
        assert!(matches!(err, AppError::Provider(message) if message == "semantic search is off"));
        assert_eq!(probe.embeds.load(Ordering::SeqCst), 0);
        assert_eq!(probe.statuses.load(Ordering::SeqCst), 0);
        assert_eq!(switch.model().id, "probe");
    }

    #[tokio::test]
    async fn without_a_local_model_it_stays_unavailable_and_downloads_nothing() {
        let cache = tempfile::tempdir().expect("cache");
        let local = Arc::new(
            LocalEmbedder::new(LocalEmbedderConfig {
                cache_dir: cache.path().to_path_buf(),
                model: LocalModel::default(),
                threads: 0,
            })
            .without_model(),
        );
        let switch = SwitchableEmbedder::from_local(local, true);
        assert_eq!(switch.status().await, EmbedderStatus::Unavailable);
        assert!(!switch.is_enabled());
        switch.set_enabled(true);
        assert!(!switch.is_enabled());
        switch.prepare().await.expect("nothing to prepare");
        assert!(
            switch
                .embed(&["hello".into()], EmbedMode::Query)
                .await
                .is_err()
        );
        assert_eq!(switch.status().await, EmbedderStatus::Unavailable);
        assert_eq!(std::fs::read_dir(cache.path()).expect("dir").count(), 0);
    }

    #[tokio::test]
    async fn on_delegates_status_and_embed() {
        let probe = Arc::new(Probe::new());
        let switch = SwitchableEmbedder::new(Arc::clone(&probe) as Arc<dyn Embedder>, true);
        assert_eq!(switch.status().await, EmbedderStatus::Ready);
        let vectors = switch
            .embed(&["hello".into()], EmbedMode::Query)
            .await
            .expect("embed");
        assert_eq!(vectors, vec![vec![1.0, 0.0]]);
        assert_eq!(probe.embeds.load(Ordering::SeqCst), 1);
        switch.set_enabled(false);
        assert!(!switch.is_enabled());
        assert_eq!(switch.status().await, EmbedderStatus::Disabled);
        switch.set_enabled(true);
        assert!(switch.is_enabled());
    }
}

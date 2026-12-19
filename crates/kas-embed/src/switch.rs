//! Embedder wrapper that stays silent until the user turns semantic search on.

use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
use kas_app::{AppError, AppResult};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// [`Embedder`] that reports [`EmbedderStatus::Disabled`] until switched on.
///
/// Turning the switch on does not download a model; the first [`Embedder::embed`] does.
pub struct SwitchableEmbedder {
    inner: Arc<dyn Embedder>,
    enabled: AtomicBool,
}

impl SwitchableEmbedder {
    /// Wraps `inner`. `enabled` is the persisted user choice.
    #[must_use]
    pub fn new(inner: Arc<dyn Embedder>, enabled: bool) -> Self {
        Self {
            inner,
            enabled: AtomicBool::new(enabled),
        }
    }

    /// Turns semantic search on or off. Does not load or download the inner model.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::SeqCst);
    }

    /// Whether semantic search is currently on.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
}

#[async_trait::async_trait]
impl Embedder for SwitchableEmbedder {
    fn model(&self) -> EmbedModel {
        self.inner.model()
    }

    async fn status(&self) -> EmbedderStatus {
        if self.is_enabled() {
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

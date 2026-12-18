//! Injectable delay between staggered follow-up resumes.

use std::sync::Mutex;
use std::time::Duration;

/// Sleeps for a duration (production: tokio; tests: instant / recording).
#[async_trait::async_trait]
pub trait Delay: Send + Sync {
    /// Waits for `duration`.
    async fn wait(&self, duration: Duration);
}

/// Real [`tokio::time::sleep`].
pub struct TokioDelay;

#[async_trait::async_trait]
impl Delay for TokioDelay {
    async fn wait(&self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }
}

/// No-op delay for tests that still want the follow-up task to run.
pub struct InstantDelay;

#[async_trait::async_trait]
impl Delay for InstantDelay {
    async fn wait(&self, _duration: Duration) {}
}

/// Records requested waits without sleeping (for follow-up gap assertions).
#[derive(Default)]
pub struct RecordingDelay {
    waits: Mutex<Vec<Duration>>,
}

impl RecordingDelay {
    /// Empty recorder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Snapshot of every `wait` duration requested so far.
    #[must_use]
    pub fn waits(&self) -> Vec<Duration> {
        self.waits.lock().map_or_default(|guard| guard.clone())
    }
}

#[async_trait::async_trait]
impl Delay for RecordingDelay {
    async fn wait(&self, duration: Duration) {
        if let Ok(mut guard) = self.waits.lock() {
            guard.push(duration);
        }
    }
}

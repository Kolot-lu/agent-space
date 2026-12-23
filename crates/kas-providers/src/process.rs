//! The injected process spawner every provider process goes through, plus probe timeouts.

use kas_app::{AppError, AppResult, PipedProcess, ProcessSpawner, ProcessSpec};
use std::sync::Arc;
use std::time::Duration;

/// Bound for `<cli> --version`.
pub(crate) const VERSION_PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// Bound for `<cli> auth status` / `status` probes.
pub(crate) const STATUS_PROBE_TIMEOUT: Duration = Duration::from_secs(15);
/// Bound for `<cli> logout`.
pub(crate) const LOGOUT_TIMEOUT: Duration = Duration::from_secs(30);

/// Shared [`ProcessSpawner`] handle. Defaults to one that fails every spawn, so a missing
/// wiring is loud and never falls back to spawning directly.
#[derive(Clone)]
pub(crate) struct Spawner(Arc<dyn ProcessSpawner>);

impl Spawner {
    pub(crate) fn new(spawner: Arc<dyn ProcessSpawner>) -> Self {
        Self(spawner)
    }

    pub(crate) fn shared(&self) -> Arc<dyn ProcessSpawner> {
        Arc::clone(&self.0)
    }
}

impl Default for Spawner {
    fn default() -> Self {
        Self(Arc::new(UnwiredSpawner))
    }
}

impl std::fmt::Debug for Spawner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Spawner")
    }
}

impl std::ops::Deref for Spawner {
    type Target = dyn ProcessSpawner;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}

struct UnwiredSpawner;

#[async_trait::async_trait]
impl ProcessSpawner for UnwiredSpawner {
    async fn spawn(&self, _spec: ProcessSpec) -> AppResult<Arc<dyn PipedProcess>> {
        Err(AppError::Runtime(
            "process spawner not configured".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unwired_spawner_fails_loudly() {
        let spawner = Spawner::default();
        let Err(err) = spawner.spawn(ProcessSpec::new("tool", "/")).await else {
            panic!("unwired spawner must fail");
        };
        assert!(err.to_string().contains("not configured"), "{err}");
    }
}

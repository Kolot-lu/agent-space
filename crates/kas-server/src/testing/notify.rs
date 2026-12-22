//! In-memory [`NotifyService`] for UI harnesses.

use kas_app::testing::{FakeQuestionRepo, InMemoryAutonomyRepo};
use kas_app::{Deps, MemoryNotifyPrefs, NotifyService};
use std::sync::Arc;

/// Builds a notify service over in-memory fakes that publishes on `deps.bus`.
pub async fn test_notify_service(deps: &Deps) -> Arc<NotifyService> {
    let prefs = Arc::new(MemoryNotifyPrefs::default());
    NotifyService::load_with_events(
        deps.clone(),
        Arc::new(FakeQuestionRepo::new()),
        Arc::new(InMemoryAutonomyRepo::new()),
        prefs,
    )
    .await
    .expect("in-memory notify prefs load")
}

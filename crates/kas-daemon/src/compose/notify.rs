//! Notification wiring: switches stored in the database, delivered on the bus.

use kas_app::{Deps, NotifyService};
use kas_store::Store;
use std::sync::Arc;

/// Builds the notify service with the event-bus channel.
///
/// # Errors
/// Returns an error when the stored switches cannot be read.
pub(super) async fn build(store: &Store, deps: &Deps) -> anyhow::Result<Arc<NotifyService>> {
    NotifyService::load_with_events(
        deps.clone(),
        Arc::new(store.questions()),
        Arc::new(store.autonomy()),
        Arc::new(store.settings()),
    )
    .await
    .map_err(|err| anyhow::anyhow!("notify service: {err}"))
}

//! Background ticker and app-event listener for [`SessionService`].

use super::SessionService;
use std::sync::{Arc, Weak};
use std::time::Duration;

impl SessionService {
    /// Runs [`Self::tick`] every `period` and feeds app events to [`Self::on_event`] while the
    /// service is alive.
    pub fn spawn_background(self: &Arc<Self>, period: Duration) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        runtime.spawn(listen(Arc::downgrade(self)));
        runtime.spawn(tick_every(Arc::downgrade(self), period));
    }
}

async fn listen(weak: Weak<SessionService>) {
    let Some(owner) = weak.upgrade() else {
        return;
    };
    let mut events = owner.ports_bus().subscribe();
    drop(owner);
    while let Some(event) = events.next().await {
        let Some(service) = weak.upgrade() else {
            return;
        };
        service.on_event(&event).await;
    }
}

async fn tick_every(weak: Weak<SessionService>, period: Duration) {
    let mut interval = tokio::time::interval(period);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        interval.tick().await;
        let Some(service) = weak.upgrade() else {
            return;
        };
        service.tick().await;
    }
}

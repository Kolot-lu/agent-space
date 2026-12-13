//! Production [`Clock`], [`IdGen`] and [`EventBus`] adapters for the composition root.

use kas_app::ports::{Clock, IdGen};
use kas_app::{BroadcastEventBus, EventBus};
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

/// Wall-clock time via [`OffsetDateTime::now_utc`].
#[derive(Debug, Default)]
pub(crate) struct WallClock;

impl Clock for WallClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }
}

/// UUID v7 generator for production ids.
#[derive(Debug, Default)]
pub(crate) struct UuidV7IdGen;

impl IdGen for UuidV7IdGen {
    fn next_uuid(&self) -> Uuid {
        Uuid::now_v7()
    }
}

/// Shared production bus handle.
pub(crate) fn shared_bus() -> Arc<dyn EventBus> {
    BroadcastEventBus::shared(256)
}

//! Delivery port and the in-process event channel.

use super::notice::Notice;
use crate::{AppEvent, AppResult, EventBus};
use std::sync::Arc;

/// Where a notice goes. More channels (phone, email) can implement this later.
#[async_trait::async_trait]
pub trait NotifyChannel: Send + Sync {
    /// Delivers one notice.
    ///
    /// # Errors
    /// Returns a delivery failure; the service logs it and moves on.
    async fn deliver(&self, notice: &Notice) -> AppResult<()>;
}

/// Publishes [`AppEvent::NoticeRaised`] so connected apps can show an OS notification.
pub struct EventChannel {
    bus: Arc<dyn EventBus>,
}

impl EventChannel {
    /// Builds a channel over the application bus.
    #[must_use]
    pub fn new(bus: Arc<dyn EventBus>) -> Arc<Self> {
        Arc::new(Self { bus })
    }
}

#[async_trait::async_trait]
impl NotifyChannel for EventChannel {
    async fn deliver(&self, notice: &Notice) -> AppResult<()> {
        self.bus.publish(AppEvent::NoticeRaised(notice.clone()));
        Ok(())
    }
}

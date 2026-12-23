//! Device statuses and the change events pushed to `/control` clients.

use kas_protocol::{ControlEvent, DeviceStatus, DeviceStatusEntry, UnixMillis};
use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::broadcast;

const EVENT_BACKLOG: usize = 256;

/// Current status per device; every change is broadcast.
pub(crate) struct StatusBoard {
    statuses: Mutex<HashMap<String, DeviceStatus>>,
    events: broadcast::Sender<ControlEvent>,
}

impl StatusBoard {
    pub(crate) fn new() -> Self {
        Self {
            statuses: Mutex::new(HashMap::new()),
            events: broadcast::channel(EVENT_BACKLOG).0,
        }
    }

    pub(crate) fn subscribe(&self) -> broadcast::Receiver<ControlEvent> {
        self.events.subscribe()
    }

    /// Records `status` and pushes an event when it differs from the previous one.
    pub(crate) fn set(&self, device: &str, status: DeviceStatus) {
        let changed = {
            let mut map = self
                .statuses
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.insert(device.to_owned(), status.clone()).as_ref() != Some(&status)
        };
        if changed {
            // No receiver is fine: nobody is watching yet.
            let _ = self.events.send(ControlEvent::DeviceStatusChanged {
                device: device.to_owned(),
                status,
            });
        }
    }

    /// Pushes an event that is not a status change.
    pub(crate) fn publish(&self, event: ControlEvent) {
        let _ = self.events.send(event);
    }

    pub(crate) fn get(&self, device: &str) -> Option<DeviceStatus> {
        let map = self
            .statuses
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(device).cloned()
    }

    pub(crate) fn forget(&self, device: &str) {
        let mut map = self
            .statuses
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.remove(device);
    }

    /// One entry per device in `order`; devices without a status yet are `Connecting`.
    pub(crate) fn entries(&self, order: &[String]) -> Vec<DeviceStatusEntry> {
        order
            .iter()
            .map(|device| DeviceStatusEntry {
                device: device.clone(),
                status: self.get(device).unwrap_or(DeviceStatus::Connecting),
            })
            .collect()
    }
}

/// Milliseconds since the Unix epoch.
pub(crate) fn now_millis() -> UnixMillis {
    let nanos = time::OffsetDateTime::now_utc().unix_timestamp_nanos();
    UnixMillis(i64::try_from(nanos / 1_000_000).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_changes_are_pushed() {
        let board = StatusBoard::new();
        let mut events = board.subscribe();
        board.set("a", DeviceStatus::Connecting);
        board.set("a", DeviceStatus::Connecting);
        board.set("a", DeviceStatus::Unauthorized);
        assert!(matches!(
            events.try_recv(),
            Ok(ControlEvent::DeviceStatusChanged {
                status: DeviceStatus::Connecting,
                ..
            })
        ));
        assert!(matches!(
            events.try_recv(),
            Ok(ControlEvent::DeviceStatusChanged {
                status: DeviceStatus::Unauthorized,
                ..
            })
        ));
        assert!(events.try_recv().is_err());
    }
}

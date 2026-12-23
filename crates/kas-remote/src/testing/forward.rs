//! Test helpers for port forwards.

use super::Control;
use kas_protocol::{
    ApiError, ControlEvent, ControlOutcome, ControlOutput, ControlServerMessage, DeviceStatus,
    ForwardRecord,
};
use tokio::net::TcpListener;

/// The forward in a successful `Forward` outcome; panics otherwise.
pub fn forward_of(outcome: ControlOutcome) -> ForwardRecord {
    match outcome {
        ControlOutcome::Success {
            output: ControlOutput::Forward { forward },
        } => forward,
        other => panic!("expected a forward, got {other:?}"),
    }
}

/// The error of a failed outcome; panics on success.
pub fn failure_of(outcome: ControlOutcome) -> ApiError {
    match outcome {
        ControlOutcome::Failure { error } => error,
        other @ ControlOutcome::Success { .. } => panic!("expected a failure, got {other:?}"),
    }
}

impl Control {
    /// Waits until `device` reports itself online.
    pub async fn online(&mut self, device: &str) {
        let up =
            |status: &DeviceStatus| matches!(status, DeviceStatus::Online { .. }).then_some(());
        self.status_where(device, up).await;
    }

    /// Waits for a `ForwardsChanged` event of `device`.
    pub async fn forwards_changed(&mut self, device: &str) {
        let hit = |event: &ControlEvent| matches!(event, ControlEvent::ForwardsChanged { device: d } if d == device);
        if let Some(index) = self.events.iter().position(hit) {
            self.events.drain(..=index);
            return;
        }
        loop {
            if let ControlServerMessage::Event { event } = self.read().await.expect("event")
                && hit(&event)
            {
                return;
            }
        }
    }
}

/// A port nothing listens on right now.
pub async fn free_port() -> u16 {
    held_port().await.1
}

/// A loopback listener, and its port, which stays taken while the listener lives.
pub async fn held_port() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    (listener, port)
}

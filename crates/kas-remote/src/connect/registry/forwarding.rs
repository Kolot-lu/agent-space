//! Forwards of the registry's devices: opening one and closing them when a link drops.

use super::{Registry, Reply, failure, not_found};
use crate::connect::forward::{ForwardAuth, ForwardError, Forwards};
use crate::connect::link::Endpoint;
use kas_domain::ClientKey;
use kas_protocol::{ControlEvent, ControlOutput, DeviceStatus, ErrorCode, Transport};
use std::sync::Arc;

impl Registry {
    /// Forwards `port` of an online device to this laptop.
    pub(super) async fn open_forward(
        &self,
        device: &str,
        port: u16,
        local_port: Option<u16>,
    ) -> Reply {
        let record = self.record(device).ok_or_else(not_found)?;
        let online = matches!(
            self.ctx.board.get(device),
            Some(DeviceStatus::Online { .. })
        );
        let endpoint = self.endpoint(device, std::time::Duration::ZERO).await;
        let (true, Some(Endpoint { forwarder, .. })) = (online, endpoint) else {
            return Err(failure(
                ErrorCode::ProviderUnavailable,
                "the device is not online",
            ));
        };
        let Some(forwarder) = forwarder else {
            let unsupported = match record.transport {
                Transport::Ssh { .. } => "Forwarding over SSH arrives in a later update.",
                _ => "this connection cannot forward ports",
            };
            return Err(ForwardError::Unsupported(unsupported.into()).api());
        };
        let pinned = ClientKey::from_b64(&record.daemon_key)
            .map_err(|_| failure(ErrorCode::Unauthorized, "the pinned key is damaged"))?;
        let auth = ForwardAuth {
            keys: Arc::clone(&self.ctx.keys),
            pinned,
        };
        let forward = self
            .forwards
            .open(device, forwarder.as_ref(), auth, port, local_port)
            .await?;
        Ok(ControlOutput::Forward { forward })
    }
}

/// Closes a device's forwards whenever its link is anything but online.
pub(super) async fn close_when_offline(
    mut events: tokio::sync::broadcast::Receiver<ControlEvent>,
    forwards: Arc<Forwards>,
) {
    use tokio::sync::broadcast::error::RecvError;
    loop {
        match events.recv().await {
            Ok(ControlEvent::DeviceStatusChanged { device, status })
                if !matches!(status, DeviceStatus::Online { .. }) =>
            {
                forwards.close_device(&device);
            }
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return,
        }
    }
}

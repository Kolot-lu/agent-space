//! Who may forward a port of this machine to a paired device, and for how long.

use kas_app::{AppEvent, EventBus, PreviewService, RemoteAccessService, RemoteAudit};
use kas_domain::{ClientKey, DevicePermission};
use kas_protocol::ForwardStatus;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// Resolves when a device's key is revoked.
pub type Revocation = Pin<Box<dyn Future<Output = ()> + Send>>;

/// The checks every forward stream or WebSocket passes, whatever transport carries it.
pub struct ForwardAdmission {
    remote: Arc<RemoteAccessService>,
    preview: Arc<PreviewService>,
    bus: Arc<dyn EventBus>,
}

impl ForwardAdmission {
    /// Builds the checks over the services that know the device and the listed servers.
    #[must_use]
    pub fn new(
        remote: Arc<RemoteAccessService>,
        preview: Arc<PreviewService>,
        bus: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            remote,
            preview,
            bus,
        }
    }

    /// Judges one forward stream: the device must still be paired with Full permission, and
    /// `port` must be forwardable. `open` marks the first stream of a new forward, which is
    /// audited once, whatever the result.
    ///
    /// Returns [`ForwardStatus::Ok`], [`ForwardStatus::Refused`] or [`ForwardStatus::NotListed`].
    pub async fn admit(&self, key: &ClientKey, port: u16, open: bool) -> ForwardStatus {
        let Ok(device) = self.remote.session_of(key).await else {
            return ForwardStatus::Refused;
        };
        let status = if device.permission == DevicePermission::Full {
            self.listed(port).await
        } else {
            ForwardStatus::Refused
        };
        if open {
            let ok = status == ForwardStatus::Ok;
            self.audit(key, &device.name, port, ok).await;
        }
        status
    }

    async fn listed(&self, port: u16) -> ForwardStatus {
        match self.preview.forwardable(port).await {
            Ok(true) => ForwardStatus::Ok,
            Ok(false) => ForwardStatus::NotListed,
            Err(err) => {
                tracing::warn!(%err, "forward allow-list check failed");
                ForwardStatus::NotListed
            }
        }
    }

    /// The audit row of one opened forward. It carries the port, as the audit table has no
    /// column for arguments.
    async fn audit(&self, key: &ClientKey, name: &str, port: u16, ok: bool) {
        let command = format!("OpenForward {port}");
        let event = RemoteAudit {
            key: *key,
            name,
            command: &command,
            ok,
        };
        if let Err(err) = self.remote.record(event).await {
            tracing::warn!(%err, "remote audit write failed");
        }
    }

    /// A future that completes when `key` is revoked. It listens from the moment this is
    /// called, so ask for it before [`Self::admit`] and no revocation falls in between.
    pub fn revocation(&self, key: ClientKey) -> Revocation {
        let mut events = self.bus.subscribe();
        Box::pin(async move {
            while let Some(event) = events.next().await {
                if matches!(event, AppEvent::RemoteClientRevoked(revoked) if revoked == key) {
                    return;
                }
            }
            // A closed bus cannot revoke anyone; the forward lives until its peer leaves.
            std::future::pending::<()>().await;
        })
    }
}

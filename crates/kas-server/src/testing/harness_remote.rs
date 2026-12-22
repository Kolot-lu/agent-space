//! Remote-device pieces of the `/ui` test harness.

use axum::Router;
use axum::extract::ConnectInfo;
use kas_app::testing::{FakeDeviceCrypto, FakePairedClientRepo, FakeRemoteAuditRepo};
use kas_app::{Deps, DeviceCrypto, RemoteAccessService};
use std::net::SocketAddr;
use std::sync::Arc;

/// Overrides for the remote-device side of the harness.
#[derive(Default)]
pub struct RemoteOptions {
    /// Daemon crypto; defaults to a deterministic fake.
    pub crypto: Option<Arc<dyn DeviceCrypto>>,
    /// Pretend every connection comes from this peer address.
    pub peer: Option<SocketAddr>,
    /// Folder access; defaults to an empty temp home without a cloner.
    pub folders: Option<Arc<crate::DeviceFolders>>,
}

impl RemoteOptions {
    /// Builds the service the harness shares with the server.
    #[must_use]
    pub fn service(&self, deps: &Deps) -> Arc<RemoteAccessService> {
        let crypto = self
            .crypto
            .clone()
            .unwrap_or_else(|| Arc::new(FakeDeviceCrypto::new(9)));
        Arc::new(RemoteAccessService::new(
            Arc::new(FakePairedClientRepo::new()),
            Arc::new(FakeRemoteAuditRepo::new()),
            crypto,
            Arc::clone(&deps.clock),
            Arc::clone(&deps.bus),
            "test-daemon".into(),
        ))
    }

    /// The folder access the harness serves.
    #[must_use]
    pub fn folders(&self) -> Arc<crate::DeviceFolders> {
        self.folders.clone().unwrap_or_else(|| {
            Arc::new(crate::DeviceFolders::new(
                std::env::temp_dir().join("kas-no-home"),
            ))
        })
    }

    /// Overrides the peer address the server sees, when one was requested.
    pub(super) fn spoof_peer(&self, app: Router) -> Router {
        match self.peer {
            Some(peer) => app.layer(axum::Extension(ConnectInfo(peer))),
            None => app,
        }
    }
}

//! Who may open an iroh connection to the daemon.

use kas_app::PairedClientRepo;
use kas_domain::ClientKey;
use std::sync::Arc;

/// Decides, before any data is read, whether a peer key may talk to the daemon.
#[async_trait::async_trait]
pub trait PeerGate: Send + Sync {
    /// True when `key` is allowed to open streams.
    async fn allows(&self, key: &ClientKey) -> bool;
}

/// Tells whether a pairing code is open right now.
pub type PairingWindow = Arc<dyn Fn() -> bool + Send + Sync>;

/// Allows paired clients that are not revoked. Strangers and revoked clients get in only while a
/// pairing code is open: they need the open transport to redeem it, and the handshake inside
/// still refuses them without that code. Storage errors refuse.
pub struct RepoGate {
    repo: Arc<dyn PairedClientRepo>,
    pairing_open: PairingWindow,
}

impl RepoGate {
    /// A gate backed by the paired client table; `pairing_open` says whether a code is open.
    #[must_use]
    pub fn new(repo: Arc<dyn PairedClientRepo>, pairing_open: PairingWindow) -> Self {
        Self { repo, pairing_open }
    }
}

#[async_trait::async_trait]
impl PeerGate for RepoGate {
    async fn allows(&self, key: &ClientKey) -> bool {
        match self.repo.get(key).await {
            Ok(Some(client)) if !client.is_revoked() => true,
            Ok(_) => (self.pairing_open)(),
            Err(_) => false,
        }
    }
}

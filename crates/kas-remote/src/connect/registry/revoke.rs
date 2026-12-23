//! Revoking this laptop's key on a daemon when its device is removed.

use super::Registry;
use crate::connect::error::LinkError;
use crate::connect::session;
use kas_domain::ClientKey;
use kas_protocol::{Command, DeviceRecord};

impl Registry {
    /// Asks the daemon to revoke this laptop's key, then proves it by failing a fresh handshake.
    pub(super) async fn revoke_remote(&self, record: &DeviceRecord) -> bool {
        let Ok(pinned) = ClientKey::from_b64(&record.daemon_key) else {
            return false;
        };
        let live = self.dial_url(&record.id, std::time::Duration::ZERO).await;
        let (url, _guard) = match live {
            Some(url) => (url, None),
            None => match self.ctx.opener.open(&record.transport).await {
                Ok(opened) => (opened.url().to_owned(), Some(opened)),
                Err(_) => return false,
            },
        };
        match session::open_device(&url, &self.ctx.keys, pinned).await {
            Err(LinkError::Unauthorized) => return true,
            Err(_) => return false,
            Ok(mut conn) => {
                let command = Command::RevokeClient {
                    key: self.ctx.keys.public_key().to_b64(),
                };
                // The daemon may drop this session before the answer arrives; the fresh
                // handshake below is the proof either way.
                let _ = session::request(&mut conn.ws, command).await;
            }
        }
        matches!(
            session::open_device(&url, &self.ctx.keys, pinned).await,
            Err(LinkError::Unauthorized)
        )
    }
}

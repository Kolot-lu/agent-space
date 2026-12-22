//! Local token handshake: loopback peers only.

use super::frames::{Sender, reject, send_json};
use crate::DaemonIdentity;
use crate::auth;
use kas_protocol::{ErrorCode, PROTOCOL_VERSION, ServerMessage};

/// Checks a token `Hello`. Returns whether the session is now authenticated.
pub(super) async fn accept(
    sender: &mut Sender,
    protocol_version: u32,
    token: &str,
    expected: &str,
    peer_is_loopback: bool,
    identity: &DaemonIdentity,
) -> bool {
    if protocol_version != PROTOCOL_VERSION {
        let message = format!("client protocol {protocol_version}, server {PROTOCOL_VERSION}");
        let _ = reject(sender, ErrorCode::VersionMismatch, &message).await;
        return false;
    }
    // Same text for a wrong token and a remote peer, so the answer never says which applied.
    let token_ok = auth::token_matches(expected, token);
    if !(peer_is_loopback && token_ok) {
        let _ = reject(sender, ErrorCode::Unauthorized, "invalid ui token").await;
        return false;
    }
    send_json(sender, &welcome(identity, None)).await.is_ok()
}

/// Builds the `Welcome` frame; `permission` is set on device sessions only.
pub(super) fn welcome(
    identity: &DaemonIdentity,
    permission: Option<kas_protocol::DevicePermission>,
) -> ServerMessage {
    ServerMessage::Welcome {
        protocol_version: PROTOCOL_VERSION,
        daemon_version: identity.version.clone(),
        build_id: Some(identity.build_id.clone()),
        permission,
    }
}

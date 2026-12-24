//! Local token handshake: loopback peers only.

use super::frames::{Sender, announce_mismatch, reject, send_json};
use crate::DaemonIdentity;
use crate::auth;
use kas_protocol::{ErrorCode, PROTOCOL_VERSION, ServerMessage};

/// Checks a token `Hello`. `Some(true)` when the session is authenticated but the protocol
/// differs (maintenance only), `Some(false)` for a normal session, `None` when refused.
pub(super) async fn accept(
    sender: &mut Sender,
    protocol_version: u32,
    token: &str,
    expected: &str,
    peer_is_loopback: bool,
    identity: &DaemonIdentity,
) -> Option<bool> {
    // Same text for a wrong token and a remote peer, so the answer never says which applied.
    let token_ok = auth::token_matches(expected, token);
    if !(peer_is_loopback && token_ok) {
        let _ = reject(sender, ErrorCode::Unauthorized, "invalid ui token").await;
        return None;
    }
    if protocol_version != PROTOCOL_VERSION {
        announce_mismatch(sender, protocol_version, identity)
            .await
            .ok()?;
        return Some(true);
    }
    send_json(sender, &welcome(identity, None)).await.ok()?;
    Some(false)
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
        started_by: Some(crate::mapping::started_by(identity.started_by)),
        started_at_ms: Some(kas_protocol::UnixMillis(identity.started_at_ms)),
    }
}

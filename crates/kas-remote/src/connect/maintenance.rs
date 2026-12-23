//! Maintenance sessions over a device link: a daemon with another protocol version that has
//! authenticated this laptop keeps its socket open for the frozen `maintenance_*` frames.

use super::error::LinkError;
use super::session::{DeviceConn, Ws, next_frame, prove, recv, rejected};
use crate::DeviceKeys;
use kas_domain::ClientKey;
use kas_protocol::{
    ErrorCode, MaintenanceHello, MaintenanceReply, MaintenanceRequest, ServerMessage,
};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

/// How long the daemon gets to send `maintenance_hello` after the mismatch rejection.
const HELLO_WAIT: Duration = Duration::from_secs(3);

/// A daemon session after the signed handshake.
pub(crate) enum Opened {
    /// Same protocol: the usual session.
    Ready(DeviceConn),
    /// Another protocol: maintenance frames only.
    Maintenance(Maintenance),
}

/// An authenticated session of a daemon whose protocol differs.
pub(crate) struct Maintenance {
    pub(crate) ws: Ws,
    /// The version-mismatch rejection exactly as received.
    pub(crate) rejection_text: String,
    /// The `maintenance_hello` frame exactly as received.
    pub(crate) hello_text: String,
}

/// Runs the signed handshake; a mismatch that follows a successful login and a
/// `maintenance_hello` becomes [`Opened::Maintenance`], every other refusal is an error.
pub(crate) async fn open(
    url: &str,
    keys: &DeviceKeys,
    pinned: ClientKey,
) -> Result<Opened, LinkError> {
    let mut ws = prove(url, keys, pinned).await?;
    match recv(&mut ws).await? {
        (welcome_text, ServerMessage::Welcome { permission, .. }) => {
            Ok(Opened::Ready(DeviceConn {
                ws,
                welcome_text,
                permission,
            }))
        }
        (rejection_text, ServerMessage::Rejected { error }) => {
            if error.code == ErrorCode::VersionMismatch
                && let Some(hello_text) = hello(&mut ws).await
            {
                return Ok(Opened::Maintenance(Maintenance {
                    ws,
                    rejection_text,
                    hello_text,
                }));
            }
            Err(rejected(&error))
        }
        _ => Err(LinkError::Protocol("expected a welcome".into())),
    }
}

/// The next text frame when it is a `maintenance_hello`.
async fn hello(ws: &mut Ws) -> Option<String> {
    let next = async {
        loop {
            if let Message::Text(text) = next_frame(ws).await.ok()? {
                return Some(text.as_str().to_owned());
            }
        }
    };
    let text = tokio::time::timeout(HELLO_WAIT, next).await.ok()??;
    serde_json::from_str::<MaintenanceHello>(&text).ok()?;
    Some(text)
}

/// Whether the app may send this frame: one of the three maintenance requests.
pub(crate) fn is_request(text: &str) -> bool {
    serde_json::from_str::<MaintenanceRequest>(text).is_ok()
}

/// Whether the daemon may send this frame: a hello or a status reply.
pub(crate) fn is_reply(text: &str) -> bool {
    serde_json::from_str::<MaintenanceReply>(text).is_ok()
        || serde_json::from_str::<MaintenanceHello>(text).is_ok()
}

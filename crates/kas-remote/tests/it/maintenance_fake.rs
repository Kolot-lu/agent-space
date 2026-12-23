//! The maintenance half of the scripted daemon: mismatch rejection, hello, then status frames.

use super::fake_daemon::{Ws, send};
use futures_util::StreamExt;
use kas_protocol::{ApiError, DevicePermission, ErrorCode, MaintenanceRequest, ServerMessage};
use std::sync::Mutex;
use tokio_tungstenite::tungstenite::Message;

pub(crate) const HELLO: &str =
    r#"{"maintenance_hello":{"server_protocol":2,"daemon_version":"9.9.9","build_id":"b"}}"#;

fn status(phase: &str) -> String {
    format!(
        r#"{{"maintenance_status":{{"daemon_version":"9.9.9","phase":"{phase}","available":"9.10.0","can_install":true,"reason":null}}}}"#
    )
}

/// Sends the rejection and the hello, then answers maintenance requests like the real daemon:
/// `check` and `apply` need full control and close the session otherwise.
pub(super) async fn serve(ws: &mut Ws, permission: DevicePermission, log: &Mutex<Vec<String>>) {
    let mismatch = ServerMessage::Rejected {
        error: ApiError {
            code: ErrorCode::VersionMismatch,
            message: "client protocol 1, server 2 (daemon 9.9.9)".into(),
        },
    };
    send(ws, &mismatch).await;
    send_raw(ws, HELLO).await;
    while let Some(Ok(frame)) = ws.next().await {
        let Message::Text(text) = frame else {
            continue;
        };
        log.lock().unwrap().push(text.as_str().to_owned());
        let Ok(request) = serde_json::from_str::<MaintenanceRequest>(text.as_str()) else {
            return;
        };
        let phase = match request {
            MaintenanceRequest::Status => "ready",
            _ if permission != DevicePermission::Full => return,
            MaintenanceRequest::Check => "ready",
            MaintenanceRequest::Apply { .. } => "applying",
        };
        send_raw(ws, &status(phase)).await;
    }
}

async fn send_raw(ws: &mut Ws, text: &str) {
    use futures_util::SinkExt;
    let _ = ws.send(Message::text(text)).await;
}

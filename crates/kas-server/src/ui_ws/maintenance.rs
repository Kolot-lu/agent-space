//! Maintenance session: update a daemon whose protocol differs from the app's.
//!
//! Only the frozen messages of `kas_protocol::maintenance` are accepted; anything else closes
//! the connection. `check` and `apply` need the same rights as `CheckForUpdate` and
//! `ApplyUpdate`.

use super::UiState;
use super::frames::{Sender, send_text};
use crate::handle::Session;
use axum::extract::ws::{Message, WebSocket};
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use kas_app::RemoteAudit;
use kas_domain::DevicePermission;
use kas_protocol::{MaintenanceReply, MaintenanceRequest, MaintenanceStatus};

/// Answers maintenance requests until the peer sends anything else or goes away.
pub(super) async fn serve(
    sender: &mut Sender,
    receiver: &mut SplitStream<WebSocket>,
    state: &UiState,
    session: &Session,
) {
    while let Some(Ok(frame)) = receiver.next().await {
        match frame {
            Message::Text(text) => {
                let Ok(request) = serde_json::from_str::<MaintenanceRequest>(&text) else {
                    return;
                };
                if !run(state, session, request).await {
                    return;
                }
                if send_text(sender, &reply(state)).await.is_err() {
                    return;
                }
            }
            Message::Ping(payload) => {
                if sender.send(Message::Pong(payload)).await.is_err() {
                    return;
                }
            }
            _ => return,
        }
    }
}

/// Runs the request; `false` when the session may not do it (the connection closes).
async fn run(state: &UiState, session: &Session, request: MaintenanceRequest) -> bool {
    let name = match &request {
        MaintenanceRequest::Status => return true,
        MaintenanceRequest::Check => "MaintenanceCheck",
        MaintenanceRequest::Apply { .. } => "MaintenanceApply",
    };
    if !may_change(state, session, name).await {
        return false;
    }
    let result = match request {
        MaintenanceRequest::Apply { version } => {
            state.update.apply(&version, false).await.map(drop)
        }
        _ => state.update.check().await.map(drop),
    };
    if let Err(err) = &result {
        tracing::warn!(%err, "maintenance request failed");
    }
    audit(state, session, name, result.is_ok()).await;
    true
}

async fn may_change(state: &UiState, session: &Session, command: &str) -> bool {
    let Session::Device { key, name } = session else {
        return true;
    };
    match state.remote.authorize(key).await {
        Ok(DevicePermission::Full) => true,
        Ok(_) => {
            audit_as(state, key, name, command, false).await;
            false
        }
        Err(_) => false,
    }
}

async fn audit(state: &UiState, session: &Session, command: &str, ok: bool) {
    if let Session::Device { key, name } = session {
        audit_as(state, key, name, command, ok).await;
    }
}

async fn audit_as(
    state: &UiState,
    key: &kas_domain::ClientKey,
    name: &str,
    command: &str,
    ok: bool,
) {
    let event = RemoteAudit {
        key: *key,
        name,
        command,
        ok,
    };
    if let Err(err) = state.remote.record(event).await {
        tracing::warn!(%err, "remote audit write failed");
    }
}

fn reply(state: &UiState) -> String {
    let status = state.update.status();
    let reply = MaintenanceReply {
        maintenance_status: MaintenanceStatus {
            daemon_version: status.current,
            phase: crate::mapping::update_phase(status.phase),
            available: status.available,
            can_install: status.can_install,
            reason: status.cannot_install_reason,
        },
    };
    serde_json::to_string(&reply).unwrap_or_default()
}

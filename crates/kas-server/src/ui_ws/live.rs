//! The authenticated `/ui` loop: requests in, responses and server pushes (bus events, update
//! status) out. Local and bridged (iroh) connections both run through it.

use super::fit::{MAX_FRAME_BYTES, frame};
use super::frames::{Sender, send_text};
use crate::handle::{Handler, Session};
use crate::mapping;
use axum::extract::ws::{Message, WebSocket};
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use kas_protocol::{ClientMessage, ServerMessage};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};

/// Server-push sources of one connection.
pub(super) struct Streams<'a> {
    pub(super) events: &'a mut Option<Box<dyn kas_app::EventStream>>,
    pub(super) updates: &'a mut Option<broadcast::Receiver<kas_app::UpdateStatus>>,
}

pub(super) async fn serve(
    sender: &mut Sender,
    receiver: &mut SplitStream<WebSocket>,
    handler: Arc<Handler>,
    session: Session,
    streams: Streams<'_>,
) {
    let Streams { events, updates } = streams;
    // Serialize all outbound frames on this task, but run request handlers concurrently so one
    // slow provider call (for example set_permission_mode) never stalls list_agents / tail.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<ServerMessage>();
    let session = Arc::new(session);
    loop {
        tokio::select! {
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        dispatch_text(Arc::clone(&handler), Arc::clone(&session), out_tx.clone(), &text);
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if sender.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                }
            }
            outgoing = out_rx.recv() => {
                let Some(message) = outgoing else {
                    break;
                };
                let Some(payload) = frame(&message, MAX_FRAME_BYTES) else {
                    continue;
                };
                if send_text(sender, &payload).await.is_err() {
                    break;
                }
            }
            status = next_update(updates) => {
                match status {
                    Some(status) => {
                        let event = kas_protocol::Event::UpdateStateChanged(mapping::update_status(&status));
                        if out_tx.send(ServerMessage::Event { event }).is_err() {
                            break;
                        }
                    }
                    None => *updates = None,
                }
            }
            event = next_bus_event(events) => {
                match event {
                    Some(app_event) => {
                        if revokes_session(&session, &app_event) {
                            break;
                        }
                        let Some(event) = mapping::event(app_event) else {
                            continue;
                        };
                        let message = ServerMessage::Event { event };
                        if out_tx.send(message).is_err() {
                            break;
                        }
                    }
                    None => {
                        // Bus closed or non-waiting fake: stop polling events.
                        *events = None;
                    }
                }
            }
        }
    }
}

/// The next update status; `None` once the service is gone. A lagged receiver skips ahead:
/// every message carries the whole status.
async fn next_update(
    updates: &mut Option<broadcast::Receiver<kas_app::UpdateStatus>>,
) -> Option<kas_app::UpdateStatus> {
    let Some(receiver) = updates.as_mut() else {
        return std::future::pending().await;
    };
    loop {
        match receiver.recv().await {
            Ok(status) => return Some(status),
            Err(broadcast::error::RecvError::Lagged(_)) => {}
            Err(broadcast::error::RecvError::Closed) => return None,
        }
    }
}

async fn next_bus_event(
    events: &mut Option<Box<dyn kas_app::EventStream>>,
) -> Option<kas_app::AppEvent> {
    match events.as_mut() {
        Some(stream) => stream.next().await,
        None => std::future::pending().await,
    }
}

/// Whether `event` revokes the device this session belongs to.
fn revokes_session(session: &Session, event: &kas_app::AppEvent) -> bool {
    match (session, event) {
        (Session::Device { key, .. }, kas_app::AppEvent::RemoteClientRevoked(revoked)) => {
            key == revoked
        }
        _ => false,
    }
}

fn dispatch_text(
    handler: Arc<Handler>,
    session: Arc<Session>,
    out_tx: mpsc::UnboundedSender<ServerMessage>,
    text: &str,
) {
    let Ok(message) = serde_json::from_str::<ClientMessage>(text) else {
        return;
    };
    match message {
        ClientMessage::Hello { .. }
        | ClientMessage::DeviceHello { .. }
        | ClientMessage::DeviceProof { .. }
        | ClientMessage::PairRequest { .. } => {}
        ClientMessage::Request { id, command } => {
            tokio::spawn(async move {
                let outcome = handler.handle_session(&session, command).await;
                let _ = out_tx.send(ServerMessage::Response { id, outcome });
            });
        }
    }
}

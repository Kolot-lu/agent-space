//! `GET /forward/<port>`: raw bytes between a paired device and a port of this machine.
//!
//! After the device handshake the daemon sends one binary frame with the status byte (as on
//! iroh); on `Ok` binary frames carry the bytes both ways until either side ends.

use super::UiState;
use super::authenticate::device_only;
use super::frames::Sender;
use crate::handle::Session;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, RawQuery, State};
use axum::response::Response;
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use kas_protocol::ForwardStatus;
use std::net::Ipv4Addr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const CHUNK: usize = 16 * 1024;

pub(super) async fn upgrade(
    ws: WebSocketUpgrade,
    Path(port): Path<u16>,
    RawQuery(query): RawQuery,
    State(state): State<UiState>,
) -> Response {
    let open = query
        .as_deref()
        .is_some_and(|text| text.split('&').any(|pair| pair == "open=1"));
    ws.on_upgrade(move |socket| serve(socket, port, open, state))
}

async fn serve(socket: WebSocket, port: u16, open: bool, state: UiState) {
    let (mut sender, mut receiver) = socket.split();
    let Some(Session::Device { key, .. }) = device_only(&mut sender, &mut receiver, &state).await
    else {
        return;
    };
    // Listening before the check means a revocation cannot slip between check and copy.
    let revoked = state.forward.revocation(key);
    let status = state.forward.admit(&key, port, open).await;
    let dialed = match status {
        ForwardStatus::Ok => TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await.ok(),
        _ => None,
    };
    let status = match (&dialed, status) {
        (None, ForwardStatus::Ok) => ForwardStatus::DialFailed,
        (_, other) => other,
    };
    let sent = sender
        .send(Message::Binary(vec![status.byte()].into()))
        .await;
    let (true, Some(local)) = (sent.is_ok(), dialed) else {
        let _ = sender.send(Message::Close(None)).await;
        return;
    };
    tokio::select! {
        () = pump(&mut sender, &mut receiver, local) => {}
        () = revoked => {}
    }
    let _ = sender.send(Message::Close(None)).await;
}

/// Copies bytes between the WebSocket and the local connection until either ends.
async fn pump(sender: &mut Sender, receiver: &mut SplitStream<WebSocket>, local: TcpStream) {
    let (mut from_local, mut to_local) = local.into_split();
    let mut buffer = vec![0u8; CHUNK];
    loop {
        let keep_going = tokio::select! {
            frame = receiver.next() => match frame {
                Some(Ok(Message::Binary(bytes))) => to_local.write_all(&bytes).await.is_ok(),
                Some(Ok(Message::Close(_) | Message::Text(_)) | Err(_)) | None => false,
                Some(Ok(_)) => true,
            },
            read = from_local.read(&mut buffer) => match read {
                Ok(0) | Err(_) => false,
                Ok(count) => sender.send(binary(&buffer[..count])).await.is_ok(),
            },
        };
        if !keep_going {
            return;
        }
    }
}

fn binary(bytes: &[u8]) -> Message {
    Message::Binary(bytes.to_vec().into())
}

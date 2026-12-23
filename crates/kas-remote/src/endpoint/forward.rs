//! The daemon side of port forwards over iroh: ALPN `kas/fwd/1`.
//!
//! Every stream starts with one JSON line (`ForwardHeader`); the daemon answers with one status
//! byte and, on `Ok`, copies bytes to the port on its own loopback.

use super::gate::PeerGate;
use super::{pipe, refuse_unless_allowed};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use kas_domain::ClientKey;
use kas_protocol::{FORWARD_HEADER_LIMIT, ForwardHeader, ForwardStatus};
use std::future::Future;
use std::net::Ipv4Addr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;

/// Application protocol name of the forward link.
pub const FORWARD_ALPN: &[u8] = b"kas/fwd/1";

const HEADER_TIMEOUT: Duration = Duration::from_secs(10);
const CLOSE_REVOKED: u8 = 1;

/// Resolves when a device's key is revoked.
pub type Revocation = Pin<Box<dyn Future<Output = ()> + Send>>;

/// The rules a forward stream must pass; the daemon decides, this crate only asks.
#[async_trait::async_trait]
pub trait ForwardGate: Send + Sync {
    /// Judges one stream for `port`. `open` marks the first stream of a new forward.
    /// Returns `Ok`, `Refused` or `NotListed`.
    async fn admit(&self, key: &ClientKey, port: u16, open: bool) -> ForwardStatus;

    /// Completes when `key` is revoked; listens from the moment it is called.
    fn revocation(&self, key: ClientKey) -> Revocation;
}

/// Serves the streams of one forward connection until it ends or its client is revoked.
pub(super) async fn serve(
    conn: Connection,
    key: ClientKey,
    peers: &dyn PeerGate,
    forward: Arc<dyn ForwardGate>,
) -> Result<(), String> {
    let revoked = forward.revocation(key);
    let closing = conn.clone();
    tokio::spawn(async move {
        tokio::select! {
            () = revoked => closing.close(CLOSE_REVOKED.into(), b"revoked"),
            _ = closing.closed() => {}
        }
    });
    loop {
        let Ok((send, recv)) = conn.accept_bi().await else {
            return Ok(());
        };
        refuse_unless_allowed(&conn, peers, &key).await?;
        let forward = Arc::clone(&forward);
        tokio::spawn(serve_stream(send, recv, key, forward));
    }
}

async fn serve_stream(
    mut send: SendStream,
    mut recv: RecvStream,
    key: ClientKey,
    forward: Arc<dyn ForwardGate>,
) {
    let Some(header) = read_header(&mut recv).await else {
        return;
    };
    let mut status = forward.admit(&key, header.port, header.open).await;
    let mut local = None;
    if status == ForwardStatus::Ok {
        local = TcpStream::connect((Ipv4Addr::LOCALHOST, header.port))
            .await
            .ok();
        if local.is_none() {
            status = ForwardStatus::DialFailed;
        }
    }
    if send.write_all(&[status.byte()]).await.is_err() {
        return;
    }
    match local {
        Some(local) => pipe(send, recv, local).await,
        None => {
            let _ = send.finish();
        }
    }
}

/// Reads the header line one byte at a time, so no payload byte is consumed with it.
async fn read_header(recv: &mut RecvStream) -> Option<ForwardHeader> {
    let read = async {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        while line.len() < FORWARD_HEADER_LIMIT {
            if recv.read(&mut byte).await.ok()?? == 0 {
                return None;
            }
            if byte[0] == b'\n' {
                return serde_json::from_slice(&line).ok();
            }
            line.push(byte[0]);
        }
        None
    };
    tokio::time::timeout(HEADER_TIMEOUT, read).await.ok()?
}

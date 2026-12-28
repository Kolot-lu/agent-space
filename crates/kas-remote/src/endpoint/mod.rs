//! The iroh transport: the daemon's accepting endpoint and the settings both sides share.

mod accept;
mod forward;
mod gate;
pub(crate) mod path;
mod settings;

pub use accept::{ALPN, IrohAcceptor, IrohHints};
pub(crate) use accept::{CLOSE_UNAUTHORIZED, refuse_unless_allowed};
pub use forward::{FORWARD_ALPN, ForwardGate, Revocation};
pub use gate::{PairingWindow, PeerGate, RepoGate};
pub use settings::{IrohError, IrohSettings};
pub(crate) use settings::{Tune, parse_relay};

use iroh::endpoint::{RecvStream, SendStream};
use tokio::net::TcpStream;

/// Copies bytes both ways between a local TCP connection and one iroh stream until either ends.
pub(crate) async fn pipe(send: SendStream, recv: RecvStream, mut local: TcpStream) {
    let mut remote = tokio::io::join(recv, send);
    let _ = tokio::io::copy_bidirectional(&mut remote, &mut local).await;
}

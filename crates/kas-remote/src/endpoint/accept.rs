//! The daemon side: an endpoint that pipes each paired peer's streams to the local `/ui`.

use super::forward::{self, FORWARD_ALPN, ForwardGate};
use super::gate::PeerGate;
use super::settings::{IrohError, IrohSettings};
use crate::DeviceKeys;
use iroh::endpoint::{Connection, Incoming};
use iroh::{Endpoint, EndpointAddr};
use kas_domain::ClientKey;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;

/// Application protocol name of the daemon link.
pub const ALPN: &[u8] = b"kas/remote/1";

/// Close code of a peer the gate refused.
pub(crate) const CLOSE_UNAUTHORIZED: u8 = 1;

/// What a client needs to dial this daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrohHints {
    /// Endpoint id (the daemon public key).
    pub endpoint_id: String,
    /// Home relay URL, once the endpoint has one.
    pub relay: Option<String>,
}

/// A running endpoint. Cloning shares it; [`Self::shutdown`] stops it.
#[derive(Clone)]
pub struct IrohAcceptor {
    endpoint: Endpoint,
    ui_addr: SocketAddr,
}

/// What every accepted peer is served with.
struct Serving {
    gate: Arc<dyn PeerGate>,
    ui: SocketAddr,
    forward: Option<Arc<dyn ForwardGate>>,
}

impl IrohAcceptor {
    /// Starts accepting. Peers the `gate` refuses are closed before any data is read; every
    /// other bidirectional stream is piped to the loopback `/ui` listener at `ui_addr`.
    ///
    /// # Errors
    /// [`IrohError::Bind`] when the endpoint cannot start.
    pub async fn start(
        keys: &DeviceKeys,
        settings: &IrohSettings,
        gate: Arc<dyn PeerGate>,
        ui_addr: SocketAddr,
    ) -> Result<Self, IrohError> {
        Self::launch(keys, settings, gate, ui_addr, None).await
    }

    /// Like [`Self::start`], and also serves port forwards on [`FORWARD_ALPN`], each stream
    /// judged by `forward`.
    ///
    /// # Errors
    /// [`IrohError::Bind`] when the endpoint cannot start.
    pub async fn start_with_forwards(
        keys: &DeviceKeys,
        settings: &IrohSettings,
        gate: Arc<dyn PeerGate>,
        ui_addr: SocketAddr,
        forward: Arc<dyn ForwardGate>,
    ) -> Result<Self, IrohError> {
        Self::launch(keys, settings, gate, ui_addr, Some(forward)).await
    }

    async fn launch(
        keys: &DeviceKeys,
        settings: &IrohSettings,
        gate: Arc<dyn PeerGate>,
        ui_addr: SocketAddr,
        forward: Option<Arc<dyn ForwardGate>>,
    ) -> Result<Self, IrohError> {
        let mut alpns = vec![ALPN.to_vec()];
        if forward.is_some() {
            alpns.push(FORWARD_ALPN.to_vec());
        }
        let endpoint = settings
            .builder(keys, alpns)
            .bind()
            .await
            .map_err(|err| IrohError::Bind(err.to_string()))?;
        let ui_addr = loopback_of(ui_addr);
        let serving = Arc::new(Serving {
            gate,
            ui: ui_addr,
            forward,
        });
        tokio::spawn(accept_loop(endpoint.clone(), serving));
        Ok(Self { endpoint, ui_addr })
    }

    /// The endpoint id and, when `wait` allows, the home relay.
    pub async fn hints(&self, wait: Duration) -> IrohHints {
        let _ = tokio::time::timeout(wait, self.endpoint.online()).await;
        IrohHints {
            endpoint_id: self.endpoint.id().to_string(),
            relay: self
                .endpoint
                .addr()
                .relay_urls()
                .next()
                .map(ToString::to_string),
        }
    }

    /// The loopback `/ui` listener every accepted stream is piped to.
    #[must_use]
    pub fn ui_addr(&self) -> SocketAddr {
        self.ui_addr
    }

    /// The addresses peers can dial right now.
    #[must_use]
    pub fn addr(&self) -> EndpointAddr {
        self.endpoint.addr()
    }

    /// The local UDP sockets the endpoint listens on.
    #[must_use]
    pub fn bound_sockets(&self) -> Vec<SocketAddr> {
        self.endpoint.bound_sockets()
    }

    /// Resolves once the endpoint is reachable through a relay.
    pub async fn online(&self) {
        self.endpoint.online().await;
    }

    /// Closes every connection and stops accepting.
    pub async fn shutdown(&self) {
        self.endpoint.close().await;
    }
}

/// The address a local pipe dials: the listener's port on that machine's loopback.
fn loopback_of(bound: SocketAddr) -> SocketAddr {
    let ip = match bound.ip() {
        ip if !ip.is_unspecified() => ip,
        IpAddr::V4(_) => IpAddr::from([127, 0, 0, 1]),
        IpAddr::V6(_) => IpAddr::from(std::net::Ipv6Addr::LOCALHOST),
    };
    SocketAddr::new(ip, bound.port())
}

async fn accept_loop(endpoint: Endpoint, serving: Arc<Serving>) {
    while let Some(incoming) = endpoint.accept().await {
        let serving = Arc::clone(&serving);
        tokio::spawn(async move {
            if let Err(reason) = serve_peer(incoming, &serving).await {
                tracing::debug!(reason, "iroh peer ended");
            }
        });
    }
}

fn key_of(conn: &Connection) -> ClientKey {
    ClientKey::from_bytes(*conn.remote_id().as_bytes())
}

async fn serve_peer(incoming: Incoming, serving: &Serving) -> Result<(), String> {
    let conn = incoming.await.map_err(|err| err.to_string())?;
    let key = key_of(&conn);
    let gate = serving.gate.as_ref();
    // The door: a refused peer never gets to open a stream.
    refuse_unless_allowed(&conn, gate, &key).await?;
    if conn.alpn() == FORWARD_ALPN {
        let Some(forward) = &serving.forward else {
            return Err("forwarding is off".into());
        };
        return forward::serve(conn, key, gate, Arc::clone(forward)).await;
    }
    let ui = serving.ui;
    loop {
        let Ok((send, recv)) = conn.accept_bi().await else {
            return Ok(());
        };
        // Checked again as each stream arrives (not before waiting for it), so a revoked client
        // is turned away at once, and a stranger whose pairing code was just redeemed by the
        // previous stream is judged after its client was saved, not in between.
        refuse_unless_allowed(&conn, gate, &key).await?;
        tokio::spawn(async move {
            if let Ok(local) = TcpStream::connect(ui).await {
                super::pipe(send, recv, local).await;
            }
        });
    }
}

pub(crate) async fn refuse_unless_allowed(
    conn: &Connection,
    gate: &dyn PeerGate,
    key: &ClientKey,
) -> Result<(), String> {
    if gate.allows(key).await {
        return Ok(());
    }
    conn.close(CLOSE_UNAUTHORIZED.into(), b"unauthorized");
    Err("peer refused".into())
}

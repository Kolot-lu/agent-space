//! Tunnels over iroh: one stream of a `kas/fwd/1` connection per local connection.

use super::tunnel::{ForwardAuth, ForwardError, Tunnel, TunnelDial};
use crate::endpoint::FORWARD_ALPN;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::{Endpoint, EndpointAddr};
use kas_protocol::{ForwardHeader, ForwardStatus};
use std::time::Duration;
use tokio::sync::Mutex;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);

/// Dials tunnels through the endpoint of an open iroh transport.
pub(crate) struct IrohDial {
    endpoint: Endpoint,
    addr: EndpointAddr,
    conn: Mutex<Option<Connection>>,
}

impl IrohDial {
    pub(crate) fn new(endpoint: Endpoint, addr: EndpointAddr) -> Self {
        Self {
            endpoint,
            addr,
            conn: Mutex::new(None),
        }
    }

    /// A new bidirectional stream; the connection is made on first use and again after it broke.
    async fn stream(&self) -> Result<(SendStream, RecvStream), ForwardError> {
        let mut cached = self.conn.lock().await;
        if let Some(conn) = cached.as_ref()
            && let Ok(stream) = conn.open_bi().await
        {
            return Ok(stream);
        }
        let connecting = self.endpoint.connect(self.addr.clone(), FORWARD_ALPN);
        let conn = tokio::time::timeout(CONNECT_TIMEOUT, connecting)
            .await
            .map_err(|_| down("the device did not answer over iroh in time"))?
            .map_err(|err| down(&format!("could not reach the device over iroh: {err}")))?;
        let stream = conn
            .open_bi()
            .await
            .map_err(|err| down(&format!("could not open a tunnel: {err}")))?;
        *cached = Some(conn);
        Ok(stream)
    }
}

fn down(message: &str) -> ForwardError {
    ForwardError::Unreachable(message.to_owned())
}

#[async_trait::async_trait]
impl TunnelDial for IrohDial {
    async fn dial(
        &self,
        _auth: &ForwardAuth,
        port: u16,
        first: bool,
    ) -> Result<Tunnel, ForwardError> {
        let (mut send, mut recv) = self.stream().await?;
        let mut line = serde_json::to_vec(&ForwardHeader { port, open: first })
            .map_err(|err| down(&err.to_string()))?;
        line.push(b'\n');
        send.write_all(&line)
            .await
            .map_err(|_| down("the tunnel closed"))?;
        let mut answer = [0u8; 1];
        let read = tokio::time::timeout(ANSWER_TIMEOUT, recv.read_exact(&mut answer));
        read.await
            .map_err(|_| down("the device did not answer in time"))?
            .map_err(|_| down("the tunnel closed"))?;
        match ForwardStatus::from_byte(answer[0]) {
            ForwardStatus::Ok => Ok(Box::new(tokio::io::join(recv, send))),
            refused => Err(ForwardError::Refused(refused)),
        }
    }
}

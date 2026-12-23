//! Tunnels over a direct link: one `/forward/<port>` WebSocket per local connection.

use super::tunnel::{ForwardAuth, ForwardError, Tunnel, TunnelDial};
use crate::connect::error::LinkError;
use crate::connect::session::{Ws, open_device};
use futures_util::{SinkExt, StreamExt};
use kas_protocol::ForwardStatus;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio_tungstenite::tungstenite::Message;
use url::Url;

const CHUNK: usize = 16 * 1024;
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

/// Dials tunnels to the daemon whose `/ui` address is `ui_url`.
pub(crate) struct DirectDial {
    ui_url: String,
}

impl DirectDial {
    pub(crate) fn new(ui_url: &str) -> Self {
        Self {
            ui_url: ui_url.to_owned(),
        }
    }

    fn url(&self, port: u16, first: bool) -> Result<String, ForwardError> {
        let mut url = Url::parse(&self.ui_url)
            .map_err(|_| ForwardError::Unreachable("not a valid device URL".into()))?;
        url.set_path(&format!("/forward/{port}"));
        url.set_query(first.then_some("open=1"));
        Ok(url.into())
    }
}

fn down(err: &LinkError) -> ForwardError {
    ForwardError::Unreachable(err.to_string())
}

#[async_trait::async_trait]
impl TunnelDial for DirectDial {
    async fn dial(
        &self,
        auth: &ForwardAuth,
        port: u16,
        first: bool,
    ) -> Result<Tunnel, ForwardError> {
        let url = self.url(port, first)?;
        let mut conn = open_device(&url, &auth.keys, auth.pinned)
            .await
            .map_err(|err| down(&err))?;
        let status = tokio::time::timeout(ANSWER_TIMEOUT, status_of(&mut conn.ws))
            .await
            .map_err(|_| ForwardError::Unreachable("the device did not answer in time".into()))?;
        match status? {
            ForwardStatus::Ok => Ok(tunnel(conn.ws)),
            refused => Err(ForwardError::Refused(refused)),
        }
    }
}

/// The daemon's answer: one binary frame holding the status byte.
async fn status_of(ws: &mut Ws) -> Result<ForwardStatus, ForwardError> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Binary(bytes))) if bytes.len() == 1 => {
                return Ok(ForwardStatus::from_byte(bytes[0]));
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            _ => return Err(ForwardError::Unreachable("the tunnel closed".into())),
        }
    }
}

/// Turns the WebSocket into a byte pipe; a task moves binary frames to and from it.
fn tunnel(ws: Ws) -> Tunnel {
    let (near, far) = tokio::io::duplex(CHUNK * 4);
    tokio::spawn(pump(ws, far));
    Box::new(near)
}

async fn pump(mut ws: Ws, far: DuplexStream) {
    let (mut from_local, mut to_local) = tokio::io::split(far);
    let mut buffer = vec![0u8; CHUNK];
    loop {
        tokio::select! {
            frame = ws.next() => match frame {
                Some(Ok(Message::Binary(bytes))) => {
                    if to_local.write_all(&bytes).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Close(_) | Message::Text(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            read = from_local.read(&mut buffer) => match read {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    let chunk = Message::Binary(buffer[..count].to_vec().into());
                    if ws.send(chunk).await.is_err() {
                        break;
                    }
                }
            },
        }
    }
    let _ = to_local.shutdown().await;
    let _ = ws.close(None).await;
}

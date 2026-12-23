//! Test support: a running sidecar plus `/control` and proxy clients (feature `testing`).

#![allow(
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::unwrap_used
)]

mod forward;
pub mod lab;

pub use forward::{failure_of, forward_of, free_port, held_port};

use crate::{DirectOpener, Sidecar, SidecarOptions, TransportOpener};
use futures_util::{SinkExt, StreamExt};
use kas_protocol::{
    ClientMessage, ControlClientMessage, ControlEvent, ControlOutcome, ControlOutput,
    ControlRequest, ControlServerMessage, DeviceRecord, DeviceStatus, PROTOCOL_VERSION, RequestId,
    ServerMessage,
};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

/// Client WebSocket type.
pub type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;
const WAIT: Duration = Duration::from_secs(10);

/// A sidecar running on an ephemeral loopback port in a temp data dir.
pub struct Rig {
    /// Bound address.
    pub addr: SocketAddr,
    /// Contents of `connect.token`.
    pub token: String,
    /// The sidecar data dir.
    pub dir: PathBuf,
    temp_dir: Option<tempfile::TempDir>,
    stop: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<()>,
}

impl Rig {
    /// Starts a sidecar with 50 ms pings in a fresh temp dir.
    pub async fn start() -> Self {
        let temp = tempfile::tempdir().expect("dir");
        let dir = temp.path().to_path_buf();
        Self::launch(
            &dir,
            Duration::from_millis(50),
            Some(temp),
            Arc::new(DirectOpener),
        )
        .await
    }

    /// Like [`Self::start`] with another transport opener; it gets the sidecar's data dir.
    pub async fn start_with(make: impl FnOnce(&Path) -> Arc<dyn TransportOpener>) -> Self {
        let temp = tempfile::tempdir().expect("dir");
        let dir = temp.path().to_path_buf();
        let opener = make(&dir);
        Self::launch(&dir, Duration::from_millis(50), Some(temp), opener).await
    }

    /// Starts a sidecar in `dir` (which may already hold a `devices.json`).
    pub async fn start_in(dir: &Path, ping: Duration) -> Self {
        Self::launch(dir, ping, None, Arc::new(DirectOpener)).await
    }

    /// Like [`Self::start_in`] with another transport opener.
    pub async fn start_in_with(
        dir: &Path,
        make: impl FnOnce(&Path) -> Arc<dyn TransportOpener>,
    ) -> Self {
        let opener = make(dir);
        Self::launch(dir, Duration::from_millis(50), None, opener).await
    }

    async fn launch(
        dir: &Path,
        ping: Duration,
        temp: Option<tempfile::TempDir>,
        opener: Arc<dyn TransportOpener>,
    ) -> Self {
        let mut options = SidecarOptions::new(dir.to_path_buf(), opener);
        options.listen = SocketAddr::from(([127, 0, 0, 1], 0));
        options.ping_interval = ping;
        let sidecar = Sidecar::bind(options).await.expect("bind");
        let addr = sidecar.local_addr().expect("addr");
        let token = std::fs::read_to_string(dir.join("connect.token")).expect("token");
        let (stop, stopped) = oneshot::channel();
        let task = tokio::spawn(async move {
            let _ = sidecar
                .serve(async {
                    let _ = stopped.await;
                })
                .await;
        });
        Self {
            addr,
            token,
            dir: dir.to_path_buf(),
            temp_dir: temp,
            stop: Some(stop),
            task,
        }
    }

    /// Stops the sidecar and waits for it to close its links.
    pub async fn stop(mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        let _ = (&mut self.task).await;
        drop(self.temp_dir.take());
    }

    /// Opens an authenticated `/control` connection.
    pub async fn control(&self) -> Control {
        let (ws, _) = connect_async(format!("ws://{}/control", self.addr))
            .await
            .expect("connect");
        let mut control = Control {
            ws,
            next_id: 1,
            events: Vec::new(),
        };
        control.hello(&self.token).await;
        control
    }

    /// Opens `/devices/<device>/ui` with `token`; returns the socket and the first frame.
    pub async fn proxy(&self, device: &str, token: &str) -> (Ws, ServerMessage) {
        let (mut ws, _) = connect_async(format!("ws://{}/devices/{device}/ui", self.addr))
            .await
            .expect("connect");
        let hello = ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            token: token.to_owned(),
            client: "test".into(),
        };
        send_text(&mut ws, serde_json::to_string(&hello).unwrap()).await;
        let first = recv_text(&mut ws).await.expect("first frame");
        (ws, serde_json::from_str(&first).unwrap())
    }
}

/// Sends one text frame.
pub async fn send_text(ws: &mut Ws, text: String) {
    ws.send(Message::text(text)).await.expect("send");
}

/// Next text frame, `None` when the socket closes.
/// Next text frame within 10 s, `None` when the socket closes.
pub async fn recv_text(ws: &mut Ws) -> Option<String> {
    let next = async {
        loop {
            match ws.next().await? {
                Ok(Message::Text(text)) => return Some(text.as_str().to_owned()),
                Ok(Message::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    };
    tokio::time::timeout(WAIT, next)
        .await
        .expect("frame in time")
}

/// A `/control` client that remembers events seen while waiting for a response.
pub struct Control {
    /// The underlying socket.
    pub ws: Ws,
    next_id: u32,
    events: Vec<ControlEvent>,
}

impl Control {
    /// Sends a hello with `token` and expects a welcome.
    pub async fn hello(&mut self, token: &str) {
        let hello = ControlClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            token: token.to_owned(),
            client: "test".into(),
        };
        send_text(&mut self.ws, serde_json::to_string(&hello).unwrap()).await;
        let reply: ControlServerMessage = self.read().await.expect("hello reply");
        assert!(
            matches!(reply, ControlServerMessage::Welcome { .. }),
            "{reply:?}"
        );
    }

    async fn read(&mut self) -> Option<ControlServerMessage> {
        let text = recv_text(&mut self.ws).await?;
        Some(serde_json::from_str(&text).unwrap())
    }

    /// Sends a request and returns its outcome, keeping events seen meanwhile.
    pub async fn call(&mut self, request: ControlRequest) -> ControlOutcome {
        let id = RequestId(self.next_id);
        self.next_id += 1;
        let frame = ControlClientMessage::Request { id, request };
        send_text(&mut self.ws, serde_json::to_string(&frame).unwrap()).await;
        loop {
            match self.read().await.expect("reply") {
                ControlServerMessage::Response { id: got, outcome } if got == id => return outcome,
                ControlServerMessage::Event { event } => self.events.push(event),
                other => panic!("unexpected frame {other:?}"),
            }
        }
    }

    /// `AddDevice` over a direct transport.
    pub async fn add(&mut self, name: &str, url: &str, code: &str) -> ControlOutcome {
        let transport = kas_protocol::Transport::Direct { url: url.into() };
        self.add_over(name, transport, code).await
    }

    /// `AddDevice` over any transport.
    pub async fn add_over(
        &mut self,
        name: &str,
        transport: kas_protocol::Transport,
        code: &str,
    ) -> ControlOutcome {
        self.call(ControlRequest::AddDevice {
            name: name.into(),
            transport,
            pair_code: kas_protocol::SensitiveString::new(code),
        })
        .await
    }

    /// Waits for a status event of `device` accepted by `pick`.
    pub async fn status_where<T>(
        &mut self,
        device: &str,
        mut pick: impl FnMut(&DeviceStatus) -> Option<T>,
    ) -> T {
        let seen = std::mem::take(&mut self.events);
        for (index, event) in seen.iter().enumerate() {
            let ControlEvent::DeviceStatusChanged { device: d, status } = event else {
                continue;
            };
            if d == device
                && let Some(hit) = pick(status)
            {
                // Later events stay for the next wait.
                self.events = seen[index + 1..].to_vec();
                return hit;
            }
        }
        loop {
            match self.read().await.expect("event") {
                ControlServerMessage::Event {
                    event: ControlEvent::DeviceStatusChanged { device: d, status },
                } if d == device => {
                    if let Some(hit) = pick(&status) {
                        return hit;
                    }
                }
                _ => {}
            }
        }
    }
}

/// The device in a successful `Device` outcome; panics otherwise.
pub fn device_of(outcome: ControlOutcome) -> DeviceRecord {
    match outcome {
        ControlOutcome::Success {
            output: ControlOutput::Device { device },
        } => device,
        other => panic!("expected a device, got {other:?}"),
    }
}

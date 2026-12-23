//! Port forwards through a real daemon, over iroh and over the direct WebSocket route.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use crate::remote_iroh::{Paired, pair_over_iroh_listing};
use crate::remote_sidecar::{Daemon, local_response, local_session, pair, start_daemon_listing};
use kas_app::testing::{FakeAgentRoots, FakeListening, FakeProcesses};
use kas_app::{AgentRoot, ListeningSocket, PreviewPorts};
use kas_domain::{AgentId, BindScope};
use kas_protocol::{
    AuditOutcomeDto, Command, CommandOutput, ControlOutcome, ControlRequest, DevicePermission,
    ErrorCode, ForwardRecord, RequestId,
};
use kas_remote::testing::lab::IrohLab;
use kas_remote::testing::{Control, Rig, failure_of, forward_of, free_port};
use kas_remote::{DeviceKeys, IrohAcceptor};
use kas_server::testing::{recv_server, send_request};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;

const AGENT_PID: u32 = 3_999_001;
const SERVER_PID: u32 = 3_999_002;
const WAIT: Duration = Duration::from_secs(20);

/// What Preview sees: the fake agent's server and a way to change it.
struct Servers {
    listening: Arc<FakeListening>,
    procs: Arc<FakeProcesses>,
    roots: Arc<FakeAgentRoots>,
}

impl Servers {
    fn new() -> Self {
        let this = Self {
            listening: Arc::default(),
            procs: Arc::default(),
            roots: Arc::default(),
        };
        let agent = AgentId::from_uuid(Uuid::from_u128(7));
        this.roots.set(vec![AgentRoot {
            agent,
            pids: vec![AGENT_PID],
            dirs: Vec::new(),
        }]);
        this.procs.set(AGENT_PID, 1, None, &["agent"]);
        this
    }

    /// Lists a server with `argv` on `port`, started by the fake agent.
    fn serve(&self, port: u16, argv: &[&str]) {
        self.procs.set(SERVER_PID, AGENT_PID, None, argv);
        self.listening.set(vec![ListeningSocket {
            pid: SERVER_PID,
            port,
            bind: BindScope::Loopback,
        }]);
    }

    fn ports(&self) -> PreviewPorts {
        PreviewPorts {
            listening: Arc::clone(&self.listening) as _,
            procs: Arc::clone(&self.procs) as _,
            roots: Arc::clone(&self.roots) as _,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Via {
    Iroh,
    Direct,
}

/// A paired sidecar, a daemon that lists an echo server for its agent, and what keeps them up.
struct Rigged {
    daemon: Daemon,
    rig: Rig,
    control: Control,
    device: String,
    echo_port: u16,
    servers: Servers,
    acceptor: Option<IrohAcceptor>,
    _lab: Option<IrohLab>,
}

impl Rigged {
    async fn start(via: Via, permission: DevicePermission) -> Self {
        let echo = TcpListener::bind("127.0.0.1:0").await.expect("echo");
        let echo_port = echo.local_addr().expect("addr").port();
        tokio::spawn(run_echo(echo));
        let servers = Servers::new();
        servers.serve(echo_port, &["node", "server.js"]);
        match via {
            Via::Iroh => {
                let lab = IrohLab::start().await;
                let Paired {
                    daemon,
                    acceptor,
                    rig,
                    mut control,
                    device,
                    ..
                } = pair_over_iroh_listing(&lab, permission, Some(servers.ports())).await;
                control.online(&device).await;
                Self {
                    daemon,
                    rig,
                    control,
                    device,
                    echo_port,
                    servers,
                    acceptor: Some(acceptor),
                    _lab: Some(lab),
                }
            }
            Via::Direct => {
                let (daemon, _) = start_daemon_listing(None, Some(servers.ports())).await;
                let rig = Rig::start().await;
                let (mut control, device) = pair(&daemon, &rig, permission).await;
                control.online(&device).await;
                Self {
                    daemon,
                    rig,
                    control,
                    device,
                    echo_port,
                    servers,
                    acceptor: None,
                    _lab: None,
                }
            }
        }
    }

    async fn open(&mut self, port: u16) -> ControlOutcome {
        let request = ControlRequest::OpenForward {
            device: self.device.clone(),
            port,
            local_port: None,
        };
        self.control.call(request).await
    }

    async fn forward_echo(&mut self) -> ForwardRecord {
        let port = self.echo_port;
        forward_of(self.open(port).await)
    }

    /// An open forward of the echo server and a connection through it.
    async fn connection(&mut self) -> (ForwardRecord, TcpStream) {
        let forward = self.forward_echo().await;
        let stream = connect(&forward).await;
        (forward, stream)
    }

    async fn finish(self) {
        self.rig.stop().await;
        if let Some(acceptor) = self.acceptor {
            acceptor.shutdown().await;
        }
    }
}

async fn run_echo(listener: TcpListener) {
    while let Ok((mut stream, _)) = listener.accept().await {
        tokio::spawn(async move {
            let (mut read, mut write) = stream.split();
            let _ = tokio::io::copy(&mut read, &mut write).await;
        });
    }
}

async fn echoed(stream: &mut TcpStream, bytes: &[u8]) {
    stream.write_all(bytes).await.expect("write");
    let mut back = vec![0u8; bytes.len()];
    tokio::time::timeout(WAIT, stream.read_exact(&mut back))
        .await
        .expect("echo in time")
        .expect("read");
    assert_eq!(back, bytes);
}

async fn connect(forward: &ForwardRecord) -> TcpStream {
    TcpStream::connect(("127.0.0.1", forward.local_port))
        .await
        .expect("connect")
}

async fn listed_servers_round_trip_bytes(via: Via) {
    let mut rigged = Rigged::start(via, DevicePermission::Full).await;
    let (_forward, mut stream) = rigged.connection().await;
    echoed(&mut stream, b"GET / HTTP/1.1\r\n\r\n").await;
    echoed(&mut stream, &vec![7u8; 100_000]).await;
    rigged.finish().await;
}

async fn a_port_that_is_not_listed_is_refused(via: Via) {
    let mut rigged = Rigged::start(via, DevicePermission::Full).await;
    let port = free_port().await;
    let error = failure_of(rigged.open(port).await);
    assert_eq!(error.code, ErrorCode::NotFound, "{error:?}");
    // A listed database is not forwardable either.
    let database = free_port().await;
    rigged.servers.serve(database, &["postgres", "-p", "5432"]);
    let error = failure_of(rigged.open(database).await);
    assert_eq!(error.code, ErrorCode::NotFound, "{error:?}");
    rigged.finish().await;
}

async fn a_view_only_device_gets_no_forward(via: Via) {
    let mut rigged = Rigged::start(via, DevicePermission::ViewOnly).await;
    let port = rigged.echo_port;
    let error = failure_of(rigged.open(port).await);
    assert_eq!(error.code, ErrorCode::Forbidden, "{error:?}");
    rigged.finish().await;
}

async fn revoking_the_device_closes_an_open_forward(via: Via) {
    let mut rigged = Rigged::start(via, DevicePermission::Full).await;
    let (_forward, mut stream) = rigged.connection().await;
    echoed(&mut stream, b"before").await;
    let client = DeviceKeys::load_or_create(&rigged.rig.dir.join("client.key")).expect("key");
    let mut local = local_session(&rigged.daemon).await;
    let revoke = Command::RevokeClient {
        key: client.public_key().to_b64(),
    };
    send_request(&mut local, RequestId(9), revoke).await;
    local_response(&mut local).await;
    let mut rest = Vec::new();
    let ended = tokio::time::timeout(WAIT, stream.read_to_end(&mut rest)).await;
    assert!(ended.is_ok(), "the forward must end after the revocation");
    rigged.finish().await;
}

async fn each_opened_forward_is_audited_once(via: Via) {
    let mut rigged = Rigged::start(via, DevicePermission::Full).await;
    let forward = rigged.forward_echo().await;
    for round in 0..3u8 {
        echoed(&mut connect(&forward).await, &[round; 8]).await;
    }
    let mut local = local_session(&rigged.daemon).await;
    let list = Command::ListRemoteAudit {
        limit: 50,
        client: None,
    };
    send_request(&mut local, RequestId(5), list).await;
    let entries = loop {
        let frame = recv_server(&mut local).await;
        if let kas_protocol::ServerMessage::Response {
            outcome:
                kas_protocol::Outcome::Success {
                    output: CommandOutput::RemoteAudit { entries },
                },
            ..
        } = frame
        {
            break entries;
        }
    };
    let opens: Vec<_> = entries
        .iter()
        .filter(|entry| entry.command.starts_with("OpenForward"))
        .collect();
    assert_eq!(opens.len(), 1, "{entries:?}");
    assert_eq!(
        opens[0].command,
        format!("OpenForward {}", rigged.echo_port)
    );
    assert_eq!(opens[0].outcome, AuditOutcomeDto::Ok);
    rigged.finish().await;
}

macro_rules! over_both {
    ($($name:ident),+ $(,)?) => {
        mod over_iroh {
            $(#[tokio::test]
            async fn $name() {
                super::$name(super::Via::Iroh).await;
            })+
        }
        mod over_direct {
            $(#[tokio::test]
            async fn $name() {
                super::$name(super::Via::Direct).await;
            })+
        }
    };
}

over_both!(
    listed_servers_round_trip_bytes,
    a_port_that_is_not_listed_is_refused,
    a_view_only_device_gets_no_forward,
    revoking_the_device_closes_an_open_forward,
    each_opened_forward_is_audited_once,
);

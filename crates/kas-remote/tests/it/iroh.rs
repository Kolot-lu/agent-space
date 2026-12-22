//! The iroh transport between a sidecar and a scripted daemon, over a local relay.

use super::fake_daemon::{Behaviour, FakeDaemon, GOOD_CODE, start};
use kas_domain::ClientKey;
use kas_protocol::{
    ClientMessage, Command, ConnectPath, ControlOutcome, ControlRequest, DevicePermission,
    DeviceRecord, DeviceStatus, RequestId, Transport, UnixMillis,
};
use kas_remote::testing::lab::IrohLab;
use kas_remote::testing::{Rig, device_of, recv_text, send_text};
use kas_remote::{DeviceId, DeviceKeys, IrohAcceptor, IrohSettings, PeerGate};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;

/// The peers a test allows; a test can withdraw one to model a revocation.
#[derive(Default)]
struct Allowed(Mutex<Vec<ClientKey>>);

#[async_trait::async_trait]
impl PeerGate for Allowed {
    async fn allows(&self, key: &ClientKey) -> bool {
        self.0.lock().unwrap().contains(key)
    }
}

struct Setup {
    fake: FakeDaemon,
    acceptor: IrohAcceptor,
    gate: Arc<Allowed>,
    rig: Rig,
}

fn fake_keys() -> DeviceKeys {
    // The scripted daemon's identity is the endpoint's identity, as on a real daemon.
    DeviceKeys::from_seed(&[2; 32])
}

async fn setup(daemon: IrohSettings, client: IrohSettings, allow_client: bool) -> Setup {
    let fake = start(2, Behaviour::Normal, Duration::from_millis(1)).await;
    let gate = Arc::new(Allowed::default());
    let acceptor = IrohAcceptor::start(&fake_keys(), &daemon, gate.clone(), fake.addr)
        .await
        .expect("acceptor");
    let rig = IrohLab::rig(&client).await;
    if allow_client {
        let key = DeviceKeys::load_or_create(&rig.dir.join("client.key")).expect("client key");
        gate.0.lock().unwrap().push(key.public_key());
    }
    Setup {
        fake,
        acceptor,
        gate,
        rig,
    }
}

fn target(fake: &FakeDaemon, relay: Option<&str>, addrs: Vec<String>) -> Transport {
    Transport::Iroh {
        endpoint_id: fake.key.to_b64(),
        relay: relay.map(Into::into),
        addrs,
    }
}

async fn online_path(
    control: &mut kas_remote::testing::Control,
    device: &str,
) -> (ConnectPath, u32) {
    control
        .status_where(device, |status| match status {
            DeviceStatus::Online { path, rtt_ms } => Some((*path, *rtt_ms)),
            _ => None,
        })
        .await
}

#[tokio::test]
async fn pairing_and_frames_round_trip_over_the_relay() {
    let lab = IrohLab::start().await;
    let s = setup(lab.relayed(), lab.relay_only(), true).await;
    let mut control = s.rig.control().await;
    let transport = target(&s.fake, Some(lab.relay_url()), Vec::new());
    let record = device_of(control.add_over("vps", transport, GOOD_CODE).await);
    assert_eq!(record.daemon_key, s.fake.key.to_b64());

    // Only the relay is possible for this client, so the path is relayed.
    let (path, _) = online_path(&mut control, &record.id).await;
    assert_eq!(path, ConnectPath::IrohRelayed);

    let (mut app, _welcome) = s.rig.proxy(&record.id, &s.rig.token).await;
    let request = serde_json::to_string(&ClientMessage::Request {
        id: RequestId(5),
        command: Command::ListPairedClients,
    })
    .unwrap();
    send_text(&mut app, request.clone()).await;
    let response = recv_text(&mut app).await.expect("response");
    let value: serde_json::Value = serde_json::from_str(&response).unwrap();
    assert_eq!(value["id"], 5);
    assert_eq!(value["outcome"]["status"], "success");
    assert_eq!(*s.fake.received.lock().unwrap(), vec![request]);
    s.rig.stop().await;
    s.acceptor.shutdown().await;
}

#[tokio::test]
async fn known_addresses_give_a_direct_path() {
    let s = setup(IrohLab::offline(), IrohLab::offline(), true).await;
    let addrs = s
        .acceptor
        .bound_sockets()
        .iter()
        .map(|socket| format!("127.0.0.1:{}", socket.port()))
        .collect();
    let mut control = s.rig.control().await;
    let record = device_of(
        control
            .add_over("vps", target(&s.fake, None, addrs), GOOD_CODE)
            .await,
    );
    let (path, _) = online_path(&mut control, &record.id).await;
    assert_eq!(path, ConnectPath::IrohDirect);
    s.rig.stop().await;
    s.acceptor.shutdown().await;
}

/// The requests the acceptor piped into the stand-in `/ui` listener within `window`.
///
/// Another process can dial a recycled loopback port, so a bare accept proves nothing. A client's
/// request names its own local forwarding port in `Host`; a stray dial straight at the listener
/// names the listener's port, and a silent probe sends nothing. Only the first kind counts.
async fn piped_requests(ui: &TcpListener, window: Duration) -> Vec<String> {
    let own = format!("host: {}", ui.local_addr().unwrap());
    let deadline = tokio::time::Instant::now() + window;
    let mut readers = tokio::task::JoinSet::new();
    while let Ok(Ok((mut socket, _))) = tokio::time::timeout_at(deadline, ui.accept()).await {
        readers.spawn(async move {
            let mut buf = vec![0; 2048];
            let read = tokio::time::timeout_at(deadline, socket.read(&mut buf)).await;
            let len = read.map_or(0, Result::unwrap_or_default);
            String::from_utf8_lossy(&buf[..len]).to_ascii_lowercase()
        });
    }
    let mut piped = Vec::new();
    while let Some(Ok(text)) = readers.join_next().await {
        if text.starts_with("get /ui") && !text.contains(&own) {
            piped.push(text);
        }
    }
    piped
}

#[tokio::test]
async fn the_stand_in_tells_a_stray_dial_from_a_piped_request() {
    use tokio::io::AsyncWriteExt;
    let ui = TcpListener::bind("127.0.0.1:0").await.expect("ui");
    let addr = ui.local_addr().unwrap();
    let dial = |host: String| async move {
        let mut socket = tokio::net::TcpStream::connect(addr).await.expect("dial");
        let request = format!("GET /ui HTTP/1.1\r\nHost: {host}\r\n\r\n");
        socket.write_all(request.as_bytes()).await.expect("write");
        socket
    };
    let _silent = tokio::net::TcpStream::connect(addr).await.expect("dial");
    let _stray = dial(addr.to_string()).await;
    let ignored = piped_requests(&ui, Duration::from_millis(300)).await;
    assert_eq!(ignored.len(), 0, "{ignored:?}");
    let _piped = dial("127.0.0.1:1".into()).await;
    let found = piped_requests(&ui, Duration::from_millis(300)).await;
    assert_eq!(found.len(), 1, "{found:?}");
}

#[tokio::test]
async fn an_unknown_peer_is_closed_before_the_ui_is_reached() {
    let lab = IrohLab::start().await;
    let ui = TcpListener::bind("127.0.0.1:0").await.expect("ui");
    let ui_addr = ui.local_addr().unwrap();
    let gate = Arc::new(Allowed::default());
    let acceptor = IrohAcceptor::start(&fake_keys(), &lab.relayed(), gate, ui_addr)
        .await
        .expect("acceptor");
    let rig = IrohLab::rig(&lab.relay_only()).await;
    let mut control = rig.control().await;
    let transport = Transport::Iroh {
        endpoint_id: fake_keys().public_key().to_b64(),
        relay: Some(lab.relay_url().into()),
        addrs: Vec::new(),
    };
    let outcome = control.add_over("vps", transport, GOOD_CODE).await;
    assert!(
        matches!(outcome, ControlOutcome::Failure { .. }),
        "{outcome:?}"
    );
    let piped = piped_requests(&ui, Duration::from_millis(500)).await;
    assert!(
        piped.is_empty(),
        "the /ui listener must never be dialled: {piped:?}"
    );
    rig.stop().await;
    acceptor.shutdown().await;
}

#[tokio::test]
async fn a_revoked_client_is_closed_on_its_next_connection() {
    let lab = IrohLab::start().await;
    let s = setup(lab.relayed(), lab.relay_only(), true).await;
    let mut control = s.rig.control().await;
    let transport = target(&s.fake, Some(lab.relay_url()), Vec::new());
    let record = device_of(control.add_over("vps", transport, GOOD_CODE).await);
    online_path(&mut control, &record.id).await;

    s.gate.0.lock().unwrap().clear();
    let reconnect = ControlRequest::ReconnectDevice {
        device: record.id.clone(),
    };
    control.call(reconnect).await;
    control
        .status_where(&record.id, |status| {
            matches!(status, DeviceStatus::Offline { .. }).then_some(())
        })
        .await;
    s.rig.stop().await;
    s.acceptor.shutdown().await;
}

#[tokio::test]
async fn a_changed_daemon_key_is_unauthorized_over_iroh() {
    let lab = IrohLab::start().await;
    let fake = start(2, Behaviour::Normal, Duration::from_millis(1)).await;
    let gate = Arc::new(Allowed::default());
    let acceptor = IrohAcceptor::start(&fake_keys(), &lab.relayed(), gate.clone(), fake.addr)
        .await
        .expect("acceptor");
    // The record pins another key than the daemon behind the endpoint presents.
    let pinned = DeviceKeys::from_seed(&[9; 32]).public_key();
    let id = DeviceId::from_key(&pinned).to_string();
    let record = DeviceRecord {
        id: id.clone(),
        name: "vps".into(),
        daemon_key: pinned.to_b64(),
        transport: target(&fake, Some(lab.relay_url()), Vec::new()),
        permission: DevicePermission::Full,
        added_at: UnixMillis(1),
        last_seen: None,
    };
    let dir = tempfile::tempdir().expect("dir");
    let file = serde_json::json!({ "devices": [record] });
    std::fs::write(dir.path().join("devices.json"), file.to_string()).expect("write");
    let client = DeviceKeys::load_or_create(&dir.path().join("client.key")).expect("client key");
    gate.0.lock().unwrap().push(client.public_key());
    let rig = IrohLab::rig_in(dir.path(), &lab.relay_only()).await;
    let mut control = rig.control().await;
    control
        .status_where(&id, |status| {
            matches!(status, DeviceStatus::Unauthorized).then_some(())
        })
        .await;
    rig.stop().await;
    acceptor.shutdown().await;
}

#[tokio::test]
async fn the_endpoint_id_is_the_device_public_key() {
    let keys = DeviceKeys::from_seed(&[4; 32]);
    let ui = TcpListener::bind("127.0.0.1:0").await.expect("ui");
    let acceptor = IrohAcceptor::start(
        &keys,
        &IrohLab::offline(),
        Arc::new(Allowed::default()),
        ui.local_addr().unwrap(),
    )
    .await
    .expect("acceptor");
    let hints = acceptor.hints(Duration::ZERO).await;
    let expected = iroh::EndpointId::from_bytes(keys.public_key().as_bytes()).unwrap();
    assert_eq!(hints.endpoint_id, expected.to_string());
    acceptor.shutdown().await;
}

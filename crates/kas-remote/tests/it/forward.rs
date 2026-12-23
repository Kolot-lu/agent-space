//! Port forwards through the sidecar against a scripted daemon.

use super::fake_daemon::{Behaviour, FakeDaemon, GOOD_CODE, start};
use kas_protocol::{
    ConnectPath, ControlOutcome, ControlOutput, ControlRequest, DeviceRecord, ErrorCode,
    ForwardRecord, ForwardState, Transport,
};
use kas_remote::testing::{Control, Rig, device_of, failure_of, forward_of, free_port, held_port};
use kas_remote::{OpenedTransport, TransportError, TransportOpener};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn online() -> (FakeDaemon, Rig, Control, DeviceRecord) {
    let fake = start(2, Behaviour::Normal, core::time::Duration::from_millis(1)).await;
    let rig = Rig::start().await;
    let mut control = rig.control().await;
    let record = device_of(control.add("vps", &fake.url(), GOOD_CODE).await);
    control.online(&record.id).await;
    (fake, rig, control, record)
}

async fn try_open(
    control: &mut Control,
    device: &str,
    port: u16,
    local_port: Option<u16>,
) -> ControlOutcome {
    let device = device.to_owned();
    let request = ControlRequest::OpenForward {
        device,
        port,
        local_port,
    };
    control.call(request).await
}

async fn open(control: &mut Control, device: &str, port: u16) -> ForwardRecord {
    forward_of(try_open(control, device, port, None).await)
}

async fn echoed(local_port: u16, bytes: &[u8]) {
    let mut stream = TcpStream::connect(("127.0.0.1", local_port))
        .await
        .expect("connect");
    stream.write_all(bytes).await.expect("write");
    let mut back = vec![0u8; bytes.len()];
    stream.read_exact(&mut back).await.expect("read");
    assert_eq!(back, bytes);
}

#[tokio::test]
async fn the_remote_port_is_used_locally_when_free() {
    let (_fake, rig, mut control, device) = online().await;
    let wanted = free_port().await;
    let forward = open(&mut control, &device.id, wanted).await;
    assert_eq!(forward.local_port, wanted);
    assert_eq!(forward.remote_port, wanted);
    assert_eq!(forward.state, ForwardState::Open);
    echoed(forward.local_port, b"hello").await;
    rig.stop().await;
}

#[tokio::test]
async fn a_taken_local_port_falls_back_to_an_ephemeral_one() {
    let (_fake, rig, mut control, device) = online().await;
    let (_holder, taken) = held_port().await;
    let forward = open(&mut control, &device.id, taken).await;
    assert_eq!(forward.remote_port, taken);
    assert_ne!(forward.local_port, taken);
    assert_ne!(forward.local_port, 0);
    echoed(forward.local_port, b"fallback").await;
    rig.stop().await;
}

#[tokio::test]
async fn an_explicit_local_port_that_is_taken_is_an_error() {
    let (_fake, rig, mut control, device) = online().await;
    let (_holder, taken) = held_port().await;
    let error = failure_of(try_open(&mut control, &device.id, 5173, Some(taken)).await);
    assert_eq!(error.code, ErrorCode::AlreadyExists);
    rig.stop().await;
}

#[tokio::test]
async fn the_daemon_and_sidecar_ports_are_never_taken_locally() {
    let (_fake, rig, mut control, device) = online().await;
    for port in [7420, 7430, rig.addr.port()] {
        let forward = open(&mut control, &device.id, port).await;
        assert_ne!(forward.local_port, port, "remote {port}");
    }
    let outcome = try_open(&mut control, &device.id, 5173, Some(7430)).await;
    assert_eq!(failure_of(outcome).code, ErrorCode::AlreadyExists);
    rig.stop().await;
}

#[tokio::test]
async fn only_the_first_stream_of_a_forward_asks_for_an_audit() {
    let (fake, rig, mut control, device) = online().await;
    let forward = open(&mut control, &device.id, free_port().await).await;
    for round in 0..3u8 {
        echoed(forward.local_port, &[round; 4]).await;
    }
    let log: Vec<String> = fake
        .received
        .lock()
        .unwrap()
        .iter()
        .filter(|line| line.starts_with("forward "))
        .cloned()
        .collect();
    let opens = log.iter().filter(|line| line.ends_with("?open=1")).count();
    assert_eq!(opens, 1, "{log:?}");
    assert_eq!(log.len(), 4, "{log:?}");
    rig.stop().await;
}

#[tokio::test]
async fn opening_the_same_port_twice_returns_the_open_forward() {
    let (_fake, rig, mut control, device) = online().await;
    let port = free_port().await;
    let first = open(&mut control, &device.id, port).await;
    assert_eq!(open(&mut control, &device.id, port).await, first);
    let listed = control
        .call(ControlRequest::ListForwards { device: None })
        .await;
    let ControlOutcome::Success {
        output: ControlOutput::Forwards { forwards },
    } = listed
    else {
        panic!("expected a list");
    };
    assert_eq!(forwards, vec![first]);
    rig.stop().await;
}

#[tokio::test]
async fn closing_a_forward_stops_its_listener_and_says_so() {
    let (_fake, rig, mut control, device) = online().await;
    let forward = open(&mut control, &device.id, free_port().await).await;
    let closed = forward_of(
        control
            .call(ControlRequest::CloseForward {
                device: device.id.clone(),
                local_port: forward.local_port,
            })
            .await,
    );
    assert_eq!(closed.state, ForwardState::Closed);
    assert_refused(forward.local_port).await;
    let again = ControlRequest::CloseForward {
        device: device.id.clone(),
        local_port: forward.local_port,
    };
    assert_eq!(
        failure_of(control.call(again).await).code,
        ErrorCode::NotFound
    );
    rig.stop().await;
}

/// Waits until nothing accepts connections on `port` any more.
async fn assert_refused(port: u16) {
    let gone = async {
        while TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(core::time::Duration::from_secs(10), gone)
        .await
        .expect("the listener closes");
}

#[tokio::test]
async fn removing_the_device_closes_its_listeners() {
    let (_fake, rig, mut control, device) = online().await;
    let forward = open(&mut control, &device.id, free_port().await).await;
    let removed = control
        .call(ControlRequest::RemoveDevice {
            device: device.id.clone(),
            revoke_remote: false,
        })
        .await;
    assert!(matches!(removed, ControlOutcome::Success { .. }));
    assert_refused(forward.local_port).await;
    rig.stop().await;
}

#[tokio::test]
async fn a_link_that_drops_closes_the_forwards_of_its_device() {
    let (_fake, rig, mut control, device) = online().await;
    let forward = open(&mut control, &device.id, free_port().await).await;
    let reconnect = control
        .call(ControlRequest::ReconnectDevice {
            device: device.id.clone(),
        })
        .await;
    assert!(matches!(reconnect, ControlOutcome::Success { .. }));
    control.forwards_changed(&device.id).await;
    assert_refused(forward.local_port).await;
    rig.stop().await;
}

#[tokio::test]
async fn stopping_the_sidecar_closes_every_listener() {
    let (_fake, rig, mut control, device) = online().await;
    let forward = open(&mut control, &device.id, free_port().await).await;
    rig.stop().await;
    assert_refused(forward.local_port).await;
}

/// An ssh-like opener: a transport with no forwarding, pointing at the scripted daemon.
struct NoForward(String);

#[async_trait::async_trait]
impl TransportOpener for NoForward {
    async fn open(&self, _: &Transport) -> Result<OpenedTransport, TransportError> {
        Ok(OpenedTransport::new(
            format!("{}/ui", self.0),
            ConnectPath::Ssh,
            (),
        ))
    }
}

#[tokio::test]
async fn an_ssh_device_gets_the_later_update_message() {
    let fake = start(2, Behaviour::Normal, core::time::Duration::from_millis(1)).await;
    let rig = Rig::start_with({
        let url = fake.url();
        move |_| std::sync::Arc::new(NoForward(url)) as std::sync::Arc<dyn TransportOpener>
    })
    .await;
    let mut control = rig.control().await;
    let transport = Transport::Ssh {
        target: "user@example.invalid".into(),
        port: None,
        identity_file: None,
        remote_port: 7420,
    };
    let record = device_of(control.add_over("vps", transport, GOOD_CODE).await);
    control.online(&record.id).await;
    let error = failure_of(try_open(&mut control, &record.id, 5173, None).await);
    assert_eq!(
        error.message,
        "Forwarding over SSH arrives in a later update."
    );
    rig.stop().await;
}

#[tokio::test]
async fn an_unknown_device_cannot_forward() {
    let (_fake, rig, mut control, _device) = online().await;
    let outcome = try_open(&mut control, "nope", 5173, None).await;
    assert_eq!(failure_of(outcome).code, ErrorCode::NotFound);
    rig.stop().await;
}

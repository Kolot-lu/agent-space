//! Forwards over ssh: the sidecar checks the device's own listing, then tells ssh.

use super::fake_daemon::{Behaviour, GOOD_CODE, start};
use super::preview_fake::{DATABASE, FRONTEND, PRIVILEGED, STOPPED};
use kas_protocol::{
    ConnectPath, ControlOutcome, ControlOutput, ControlRequest, DeviceRecord, ErrorCode,
    ForwardRecord, ForwardState, Transport,
};
use kas_remote::testing::{Control, Rig, device_of, failure_of, forward_of, free_port};
use kas_remote::{OpenedTransport, SshForwards, SshPortForwarder, TransportError, TransportOpener};
use std::sync::{Arc, Mutex};

/// Records what the sidecar asks ssh to do.
#[derive(Default)]
struct Recorder {
    calls: Mutex<Vec<String>>,
    refuse: bool,
}

impl Recorder {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl SshPortForwarder for Recorder {
    async fn add(&self, local_port: u16, remote_port: u16) -> Result<(), String> {
        if self.refuse {
            return Err("Address already in use".into());
        }
        let call = format!("add {local_port} {remote_port}");
        self.calls.lock().unwrap().push(call);
        Ok(())
    }

    fn cancel(&self, local_port: u16, remote_port: u16) {
        let call = format!("cancel {local_port} {remote_port}");
        self.calls.lock().unwrap().push(call);
    }
}

/// An ssh-like opener: the scripted daemon plus an ssh forwarder over the recorder.
struct SshLike {
    url: String,
    daemon_port: u16,
    ports: Arc<Recorder>,
}

#[async_trait::async_trait]
impl TransportOpener for SshLike {
    async fn open(&self, _: &Transport) -> Result<OpenedTransport, TransportError> {
        let ui = format!("{}/ui", self.url);
        let forwarder = SshForwards::new(&ui, self.daemon_port, self.ports.clone());
        Ok(OpenedTransport::new(ui, ConnectPath::Ssh, ()).with_forwarder(Arc::new(forwarder)))
    }
}

struct Setup {
    rig: Rig,
    control: Control,
    device: DeviceRecord,
    ports: Arc<Recorder>,
}

async fn online(behaviour: Behaviour, daemon_port: u16, refuse: bool) -> Setup {
    let fake = start(2, behaviour, core::time::Duration::from_millis(1)).await;
    let ports = Arc::new(Recorder {
        refuse,
        ..Recorder::default()
    });
    let rig = Rig::start_with({
        let (url, ports) = (fake.url(), Arc::clone(&ports));
        move |_| {
            Arc::new(SshLike {
                url,
                daemon_port,
                ports,
            }) as Arc<dyn TransportOpener>
        }
    })
    .await;
    let mut control = rig.control().await;
    let transport = Transport::Ssh {
        target: "user@example.invalid".into(),
        port: None,
        identity_file: None,
        remote_port: daemon_port,
    };
    let device = device_of(control.add_over("vps", transport, GOOD_CODE).await);
    control.online(&device.id).await;
    Setup {
        rig,
        control,
        device,
        ports,
    }
}

async fn try_open(setup: &mut Setup, port: u16) -> ControlOutcome {
    let request = ControlRequest::OpenForward {
        device: setup.device.id.clone(),
        port,
        local_port: None,
    };
    setup.control.call(request).await
}

async fn refused(behaviour: Behaviour, daemon_port: u16, port: u16, code: ErrorCode) {
    let mut setup = online(behaviour, daemon_port, false).await;
    let error = failure_of(try_open(&mut setup, port).await);
    assert_eq!(error.code, code, "{}", error.message);
    assert!(setup.ports.calls().is_empty(), "ssh was not to be asked");
    setup.rig.stop().await;
}

#[tokio::test]
async fn a_listed_port_is_forwarded_through_ssh() {
    let mut setup = online(Behaviour::Normal, 7420, false).await;
    let forward: ForwardRecord = forward_of(try_open(&mut setup, FRONTEND).await);
    assert_eq!(forward.state, ForwardState::Open);
    assert_eq!(forward.remote_port, FRONTEND);
    let local = forward.local_port;
    assert_eq!(setup.ports.calls(), [format!("add {local} {FRONTEND}")]);
    setup.rig.stop().await;
}

#[tokio::test]
async fn a_port_no_agent_serves_is_refused_before_ssh() {
    let unlisted = free_port().await;
    refused(Behaviour::Normal, 7420, unlisted, ErrorCode::NotFound).await;
}

#[tokio::test]
async fn databases_stopped_servers_and_privileged_ports_are_refused_before_ssh() {
    refused(Behaviour::Normal, 7420, DATABASE, ErrorCode::NotFound).await;
    refused(Behaviour::Normal, 7420, STOPPED, ErrorCode::NotFound).await;
    refused(Behaviour::Normal, 7420, PRIVILEGED, ErrorCode::Forbidden).await;
}

#[tokio::test]
async fn the_daemons_own_port_is_refused_before_ssh() {
    refused(Behaviour::Normal, FRONTEND, FRONTEND, ErrorCode::Forbidden).await;
}

#[tokio::test]
async fn a_view_only_device_gets_no_forwards() {
    refused(Behaviour::ViewOnly, 7420, FRONTEND, ErrorCode::Forbidden).await;
}

#[tokio::test]
async fn an_ssh_failure_is_reported_and_leaves_no_forward() {
    let mut setup = online(Behaviour::Normal, 7420, true).await;
    let error = failure_of(try_open(&mut setup, FRONTEND).await);
    assert_eq!(error.code, ErrorCode::ProviderUnavailable);
    assert!(error.message.contains("Address already in use"));
    let listed = setup
        .control
        .call(ControlRequest::ListForwards {
            device: Some(setup.device.id.clone()),
        })
        .await;
    let ControlOutcome::Success {
        output: ControlOutput::Forwards { forwards },
    } = listed
    else {
        panic!("forwards not listed");
    };
    assert_eq!(forwards.len(), 0);
    setup.rig.stop().await;
}

#[tokio::test]
async fn closing_a_forward_cancels_it_in_ssh() {
    let mut setup = online(Behaviour::Normal, 7420, false).await;
    let forward = forward_of(try_open(&mut setup, FRONTEND).await);
    let local = forward.local_port;
    let closed = setup
        .control
        .call(ControlRequest::CloseForward {
            device: setup.device.id.clone(),
            local_port: local,
        })
        .await;
    assert!(matches!(closed, ControlOutcome::Success { .. }));
    assert_eq!(
        setup.ports.calls(),
        [
            format!("add {local} {FRONTEND}"),
            format!("cancel {local} {FRONTEND}"),
        ]
    );
    setup.rig.stop().await;
}

#[tokio::test]
async fn removing_the_device_cancels_its_forwards() {
    let mut setup = online(Behaviour::Normal, 7420, false).await;
    let local = forward_of(try_open(&mut setup, FRONTEND).await).local_port;
    let removed = setup
        .control
        .call(ControlRequest::RemoveDevice {
            device: setup.device.id.clone(),
            revoke_remote: false,
        })
        .await;
    assert!(matches!(removed, ControlOutcome::Success { .. }));
    assert_eq!(
        setup.ports.calls().last().map(String::as_str),
        Some(format!("cancel {local} {FRONTEND}").as_str())
    );
    setup.rig.stop().await;
}

#[tokio::test]
async fn stopping_the_sidecar_cancels_every_forward() {
    let mut setup = online(Behaviour::Normal, 7420, false).await;
    let local = forward_of(try_open(&mut setup, FRONTEND).await).local_port;
    let ports = Arc::clone(&setup.ports);
    setup.rig.stop().await;
    assert_eq!(
        ports.calls().last().map(String::as_str),
        Some(format!("cancel {local} {FRONTEND}").as_str())
    );
}

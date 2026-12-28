//! A real daemon with `--iroh`: pairing and the device handshake through the sidecar.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use crate::common::{compose, compose_options};
use crate::remote_sidecar::{
    Daemon, assert_mutation_forbidden, assert_relay_matches_local, assert_welcome_permission,
    local_response, local_session, pairing_code, start_daemon_listing, start_daemon_with,
};
use clap::Parser;
use kas_daemon::{Cli, Commands, PairCliArgs, run_pair_io};
use kas_protocol::{
    ClientMessage, Command, ConnectPath, ControlOutcome, ControlRequest, DevicePermission,
    DeviceStatus, ErrorCode, PROTOCOL_VERSION, RequestId, ServerMessage, Transport,
};
use kas_remote::testing::lab::IrohLab;
use kas_remote::testing::{Control, Rig, device_of};

const UI_TOKEN: &str = "ui-token";
use kas_domain::ClientKey;
use kas_remote::{DeviceKeys, IrohAcceptor};
use kas_server::testing::{connect, recv_server, send_client, send_request};
use std::time::{Duration, Instant};

pub(crate) struct Paired {
    pub(crate) daemon: Daemon,
    pub(crate) acceptor: IrohAcceptor,
    pub(crate) rig: Rig,
    pub(crate) control: Control,
    pub(crate) device: String,
    transport: Transport,
}

/// The daemon's key and how to reach it through the lab relay.
fn iroh_target(daemon: &Daemon, lab: &IrohLab) -> (ClientKey, Transport) {
    let key = DeviceKeys::load_or_create(&daemon.data.path().join("device.key"))
        .expect("daemon key")
        .public_key();
    let transport = Transport::Iroh {
        endpoint_id: key.to_b64(),
        relay: Some(lab.relay_url().into()),
        addrs: Vec::new(),
    };
    (key, transport)
}

async fn pair_over_iroh(lab: &IrohLab, permission: DevicePermission) -> Paired {
    pair_over_iroh_listing(lab, permission, None).await
}

/// Pairs a sidecar with an iroh daemon whose Preview sees the servers in `ports`.
pub(crate) async fn pair_over_iroh_listing(
    lab: &IrohLab,
    permission: DevicePermission,
    ports: Option<kas_app::PreviewPorts>,
) -> Paired {
    let (daemon, acceptor) = start_daemon_listing(Some(lab.relayed()), ports).await;
    let acceptor = acceptor.expect("iroh is on");
    let rig = IrohLab::rig(&lab.relay_only()).await;
    let code = pairing_code(&daemon, permission).await;
    let (key, transport) = iroh_target(&daemon, lab);
    let mut control = rig.control().await;
    let record = device_of(control.add_over("home", transport.clone(), &code).await);
    assert_eq!(record.daemon_key, key.to_b64());
    assert_eq!(record.permission, permission);
    Paired {
        daemon,
        acceptor,
        rig,
        control,
        device: record.id,
        transport,
    }
}

#[tokio::test]
async fn a_full_device_handshakes_and_gets_the_same_answers_over_iroh() {
    let lab = IrohLab::start().await;
    let mut p = pair_over_iroh(&lab, DevicePermission::Full).await;
    let path = p
        .control
        .status_where(&p.device, |status| match status {
            DeviceStatus::Online { path, .. } => Some(*path),
            _ => None,
        })
        .await;
    assert_eq!(path, ConnectPath::IrohRelayed);

    let (mut app, welcome) = p.rig.proxy(&p.device, &p.rig.token).await;
    assert_welcome_permission(&welcome, DevicePermission::Full);
    let mut local = local_session(&p.daemon).await;
    assert_relay_matches_local(&mut local, &mut app).await;
    p.rig.stop().await;
    p.acceptor.shutdown().await;
}

#[tokio::test]
async fn a_view_only_device_stays_view_only_over_iroh() {
    let lab = IrohLab::start().await;
    let p = pair_over_iroh(&lab, DevicePermission::ViewOnly).await;
    let (mut app, welcome) = p.rig.proxy(&p.device, &p.rig.token).await;
    assert_welcome_permission(&welcome, DevicePermission::ViewOnly);
    assert_mutation_forbidden(&mut app).await;
    p.rig.stop().await;
    p.acceptor.shutdown().await;
}

#[tokio::test]
async fn a_revoked_device_comes_back_over_iroh_only_with_a_new_code() {
    let lab = IrohLab::start().await;
    let mut p = pair_over_iroh(&lab, DevicePermission::Full).await;
    // Revoking mid-handshake would be refused at the hello (`Unauthorized`) and never go
    // `Offline`; so revoke only once a live session exists.
    p.control
        .status_where(&p.device, |status| {
            matches!(status, DeviceStatus::Online { .. }).then_some(())
        })
        .await;
    let client = DeviceKeys::load_or_create(&p.rig.dir.join("client.key")).expect("client key");
    let mut local = local_session(&p.daemon).await;
    let revoke = Command::RevokeClient {
        key: client.public_key().to_b64(),
    };
    send_request(&mut local, RequestId(4), revoke).await;
    local_response(&mut local).await;
    // The live session is dropped; every new connection is closed at the door.
    p.control
        .status_where(&p.device, |status| {
            matches!(status, DeviceStatus::Offline { .. }).then_some(())
        })
        .await;
    let remove = ControlRequest::RemoveDevice {
        device: p.device.clone(),
        revoke_remote: false,
    };
    p.control.call(remove).await;
    let closed = p
        .control
        .add_over("again", p.transport.clone(), "ABCDE-FGHJK")
        .await;
    assert_refused_at_the_door(&closed);

    // With a code open it is judged like a stranger: a wrong code is refused by the daemon...
    let code = pairing_code(&p.daemon, DevicePermission::ViewOnly).await;
    let wrong = p
        .control
        .add_over("again", p.transport.clone(), "WRONG-CODE0")
        .await;
    let ControlOutcome::Failure { error } = wrong else {
        panic!("must fail");
    };
    assert_eq!(error.code, ErrorCode::Unauthorized);
    // ...and only the new code brings it back, with the permission of that code.
    let again = device_of(
        p.control
            .add_over("again", p.transport.clone(), &code)
            .await,
    );
    assert_eq!(again.permission, DevicePermission::ViewOnly);
    p.control
        .status_where(&again.id, |status| {
            matches!(status, DeviceStatus::Online { .. }).then_some(())
        })
        .await;
    p.rig.stop().await;
    p.acceptor.shutdown().await;
}

/// The failure of a transport that was closed, as opposed to a pairing code that was refused.
fn assert_refused_at_the_door(outcome: &ControlOutcome) {
    let ControlOutcome::Failure { error } = outcome else {
        panic!("must fail, got {outcome:?}");
    };
    assert_eq!(error.code, ErrorCode::ProviderUnavailable, "{error:?}");
    assert!(error.message.contains("refused this computer"), "{error:?}");
}

#[tokio::test]
async fn a_stranger_is_closed_unless_a_pairing_code_is_open() {
    let lab = IrohLab::start().await;
    let (daemon, acceptor) = start_daemon_with(Some(lab.relayed())).await;
    let acceptor = acceptor.expect("iroh is on");
    let rig = IrohLab::rig(&lab.relay_only()).await;
    let (_, transport) = iroh_target(&daemon, &lab);
    let mut control = rig.control().await;
    let closed = control
        .add_over("home", transport.clone(), "ABCDE-FGHJK")
        .await;
    assert_refused_at_the_door(&closed);

    // With a code open the stranger gets in, and a wrong code is then refused by the daemon.
    pairing_code(&daemon, DevicePermission::Full).await;
    let wrong = control.add_over("home", transport, "WRONG-CODE0").await;
    let ControlOutcome::Failure { error } = wrong else {
        panic!("must fail");
    };
    assert_eq!(error.code, ErrorCode::Unauthorized);
    rig.stop().await;
    acceptor.shutdown().await;
}

#[tokio::test]
async fn the_bridge_refuses_the_local_token_login() {
    let lab = IrohLab::start().await;
    let (daemon, acceptor) = start_daemon_with(Some(lab.relayed())).await;
    let acceptor = acceptor.expect("iroh is on");
    // The same token works on the daemon's own listener...
    let _local = local_session(&daemon).await;
    // ...but not through the listener the iroh streams are piped to.
    let mut bridged = connect(&format!("ws://{}/ui", acceptor.ui_addr())).await;
    let hello = ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        token: UI_TOKEN.into(),
        client: "bridge-test".into(),
    };
    send_client(&mut bridged, &hello).await;
    let reply = recv_server(&mut bridged).await;
    assert!(
        matches!(reply, ServerMessage::Rejected { error } if error.code == ErrorCode::Unauthorized),
        "a token hello must be refused on the bridge"
    );
    acceptor.shutdown().await;
}

#[tokio::test]
async fn kas_pair_shows_the_iroh_id_and_relay() {
    let lab = IrohLab::start().await;
    let (daemon, acceptor) = start_daemon_with(Some(lab.relayed())).await;
    let acceptor = acceptor.expect("iroh is on");
    let deadline = Instant::now() + Duration::from_secs(30);
    let text = loop {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let args = PairCliArgs {
            bind: daemon.addr,
            token: Some("ui-token".into()),
            data_dir: Some(daemon.data.path().to_path_buf()),
            view_only: false,
            name: None,
        };
        assert_eq!(run_pair_io(args, &mut out, &mut err).await, 0);
        let text = String::from_utf8_lossy(&out).into_owned();
        // The relay is advertised once the endpoint has connected to it.
        if text.contains("iroh relay:") || Instant::now() > deadline {
            break text;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let hints = acceptor.hints(Duration::from_secs(5)).await;
    assert!(
        text.contains(&format!("iroh id:      {}", hints.endpoint_id)),
        "{text}"
    );
    assert!(text.contains("iroh relay:   https://"), "{text}");
    let link = text.lines().find(|l| l.starts_with("Link:")).expect("link");
    assert!(
        link.contains(&format!("&iroh={}", hints.endpoint_id)),
        "{link}"
    );
    assert!(link.contains("&relay=https%3A%2F%2F"), "{link}");
    acceptor.shutdown().await;
}

#[tokio::test]
async fn a_daemon_without_iroh_opens_no_endpoint_and_prints_no_iroh_hints() {
    let data = tempfile::tempdir().expect("data");
    std::fs::write(data.path().join("iroh.json"), r#"{"endpoint_id":"stale"}"#).expect("stale");
    let composed = compose(compose_options(&data, "token"))
        .await
        .expect("compose");
    assert!(composed.iroh.is_none());
    assert!(
        !data.path().join("iroh.json").exists(),
        "a stale address must go"
    );
}

#[test]
fn the_serve_flags_parse_and_default_to_off() {
    let serve = |args: &[&str]| {
        let mut argv = vec!["kas", "serve"];
        argv.extend_from_slice(args);
        Cli::try_parse_from(argv).map(|cli| match cli.command {
            Commands::Serve(serve) => serve,
            _ => panic!("expected serve"),
        })
    };
    let off = serve(&[]).expect("parse");
    assert!(!off.iroh && off.iroh_relay.is_none() && !off.iroh_no_default_relays);
    let on = serve(&[
        "--iroh",
        "--iroh-relay",
        "https://relay.example.invalid",
        "--iroh-no-default-relays",
    ])
    .expect("parse");
    assert!(on.iroh && on.iroh_no_default_relays);
    assert_eq!(
        on.iroh_relay.as_deref(),
        Some("https://relay.example.invalid")
    );
    assert!(serve(&["--iroh-relay", "https://relay.example.invalid"]).is_err());
}

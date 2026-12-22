//! Pairing through `/control` and the relayed `/ui` session.

use super::fake_daemon::{Behaviour, FakeDaemon, GOOD_CODE, start, welcome};
use kas_protocol::{
    ApiError, ClientMessage, Command, ControlOutcome, ControlOutput, ControlRequest,
    DevicePermission, DeviceRecord, ErrorCode, Event, ProjectId, RequestId, ServerMessage,
    Transport,
};
use kas_remote::DeviceId;
use kas_remote::testing::Control;
use kas_remote::testing::{Rig, device_of, recv_text, send_text};
use serde_json::json;
use std::time::Duration;

async fn setup() -> (FakeDaemon, Rig, Control) {
    let fake = start(2, Behaviour::Normal, Duration::from_millis(1)).await;
    let rig = Rig::start().await;
    let control = rig.control().await;
    (fake, rig, control)
}

async fn paired() -> (FakeDaemon, Rig, Control, DeviceRecord) {
    let (fake, rig, mut control) = setup().await;
    let record = device_of(control.add("vps", &fake.url(), GOOD_CODE).await);
    (fake, rig, control, record)
}

#[tokio::test]
async fn adding_a_device_pins_the_daemon_key_and_saves_it() {
    let (fake, rig, mut control) = setup().await;
    let record = device_of(control.add("vps", &fake.url(), GOOD_CODE).await);
    assert_eq!(record.daemon_key, fake.key.to_b64());
    assert_eq!(record.id, DeviceId::from_key(&fake.key).to_string());
    assert_eq!(record.permission, DevicePermission::Full);
    assert!(matches!(record.transport, Transport::Direct { .. }));
    let saved = std::fs::read_to_string(rig.dir.join("devices.json")).expect("file");
    assert!(saved.contains(&record.daemon_key));
    let listed = control.call(ControlRequest::ListDevices).await;
    let ControlOutcome::Success {
        output: ControlOutput::Devices { devices },
    } = listed
    else {
        panic!("expected a list");
    };
    // The status monitor may already have stamped `last_seen`; it is not part of what pairing saves.
    let unseen = |mut device: DeviceRecord| {
        device.last_seen = None;
        device
    };
    let devices: Vec<DeviceRecord> = devices.into_iter().map(unseen).collect();
    assert_eq!(devices, vec![unseen(record)]);
    rig.stop().await;
}

#[tokio::test]
async fn a_wrong_code_adds_nothing() {
    let (fake, rig, mut control) = setup().await;
    let outcome = control.add("vps", &fake.url(), "WRONG-CODE0").await;
    let ControlOutcome::Failure {
        error: ApiError { code, .. },
    } = outcome
    else {
        panic!("must fail");
    };
    assert_eq!(code, ErrorCode::Unauthorized);
    assert!(!rig.dir.join("devices.json").exists());
    rig.stop().await;
}

#[tokio::test]
async fn adding_the_same_daemon_twice_is_refused() {
    let (fake, rig, mut control) = setup().await;
    device_of(control.add("one", &fake.url(), GOOD_CODE).await);
    let ControlOutcome::Failure { error } = control.add("two", &fake.url(), GOOD_CODE).await else {
        panic!("must fail");
    };
    assert_eq!(error.code, ErrorCode::AlreadyExists);
    rig.stop().await;
}

#[tokio::test]
async fn the_proxy_relays_frames_unchanged_in_both_directions() {
    let (fake, rig, _control, record) = paired().await;

    let (mut app, first) = rig.proxy(&record.id, &rig.token).await;
    assert_eq!(
        serde_json::to_value(&first).unwrap(),
        serde_json::to_value(welcome()).unwrap()
    );

    // A stray second hello from the app must not reach the daemon.
    let stray = r#"{"type":"hello","protocol_version":1,"token":"x","client":"c"}"#;
    send_text(&mut app, stray.into()).await;
    let request = serde_json::to_string(&ClientMessage::Request {
        id: RequestId(5),
        command: Command::ListPairedClients,
    })
    .unwrap();
    send_text(&mut app, request.clone()).await;

    let response = recv_text(&mut app).await.expect("response");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&response).unwrap(),
        json!({"type": "response", "id": 5, "outcome": {"status": "success", "output": {"type": "done"}}})
    );
    let event = recv_text(&mut app).await.expect("event");
    let expected = ServerMessage::Event {
        event: Event::ProjectDeleted {
            id: ProjectId::new("p1"),
        },
    };
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&event).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
    assert_eq!(*fake.received.lock().unwrap(), vec![request]);
    rig.stop().await;
}

#[tokio::test]
async fn removing_a_device_forgets_it() {
    let (_fake, rig, mut control, record) = paired().await;
    let outcome = control
        .call(ControlRequest::RemoveDevice {
            device: record.id.clone(),
            revoke_remote: false,
        })
        .await;
    assert_eq!(
        outcome,
        ControlOutcome::Success {
            output: ControlOutput::Removed {
                revoked_remote: false
            }
        }
    );
    let (_, first) = rig.proxy(&record.id, &rig.token).await;
    assert!(
        matches!(first, ServerMessage::Rejected { error } if error.code == ErrorCode::NotFound)
    );
    let saved = std::fs::read_to_string(rig.dir.join("devices.json")).expect("file");
    assert!(!saved.contains(&record.id));
    rig.stop().await;
}

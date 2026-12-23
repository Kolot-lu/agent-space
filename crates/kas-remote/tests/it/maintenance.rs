//! Maintenance sessions through the sidecar for a daemon whose protocol differs.

use super::fake_daemon::{Behaviour, FakeDaemon, GOOD_CODE, start};
use super::maintenance_fake::HELLO;
use kas_protocol::{DevicePermission, DeviceRecord, DeviceStatus, ErrorCode, ServerMessage};
use kas_remote::testing::{Rig, Ws, device_of, recv_text, send_text};
use serde_json::{Value, json};
use std::time::Duration;

async fn open(behaviour: Behaviour) -> (FakeDaemon, Rig, Ws, ServerMessage) {
    let fake = start(2, behaviour, Duration::from_millis(1)).await;
    let rig = Rig::start().await;
    let mut control = rig.control().await;
    let record: DeviceRecord = device_of(control.add("vps", &fake.url(), GOOD_CODE).await);
    let (app, first) = rig.proxy(&record.id, &rig.token).await;
    (fake, rig, app, first)
}

async fn session(permission: DevicePermission) -> (FakeDaemon, Rig, Ws) {
    let (fake, rig, mut app, first) = open(Behaviour::Maintenance(permission)).await;
    assert!(
        matches!(first, ServerMessage::Rejected { error } if error.code == ErrorCode::VersionMismatch)
    );
    assert_eq!(recv_text(&mut app).await.as_deref(), Some(HELLO));
    (fake, rig, app)
}

async fn ask(app: &mut Ws, request: Value) -> Option<Value> {
    send_text(app, request.to_string()).await;
    let reply = recv_text(app).await?;
    Some(serde_json::from_str(&reply).unwrap())
}

#[tokio::test]
async fn status_round_trips_through_the_sidecar() {
    let (_fake, rig, mut app) = session(DevicePermission::ViewOnly).await;
    let reply = ask(&mut app, json!({"maintenance": "status"}))
        .await
        .unwrap();
    assert_eq!(reply["maintenance_status"]["daemon_version"], "9.9.9");
    assert_eq!(reply["maintenance_status"]["available"], "9.10.0");
    rig.stop().await;
}

#[tokio::test]
async fn check_and_apply_reach_the_daemon_with_full_control() {
    let (fake, rig, mut app) = session(DevicePermission::Full).await;
    ask(&mut app, json!({"maintenance": "check"}))
        .await
        .unwrap();
    let apply = json!({"maintenance": "apply", "version": "9.10.0"});
    let reply = ask(&mut app, apply.clone()).await.unwrap();
    assert_eq!(reply["maintenance_status"]["phase"], "applying");
    let seen = fake.received.lock().unwrap().clone();
    assert_eq!(seen.len(), 2);
    assert_eq!(serde_json::from_str::<Value>(&seen[1]).unwrap(), apply);
    rig.stop().await;
}

#[tokio::test]
async fn a_view_only_apply_is_refused_by_the_daemon_and_the_session_ends() {
    let (fake, rig, mut app) = session(DevicePermission::ViewOnly).await;
    let apply = json!({"maintenance": "apply", "version": "9.10.0"});
    assert_eq!(ask(&mut app, apply).await, None);
    assert_eq!(fake.received.lock().unwrap().len(), 1);
    rig.stop().await;
}

#[tokio::test]
async fn anything_but_a_maintenance_request_closes_the_session() {
    let (fake, rig, mut app) = session(DevicePermission::Full).await;
    let request = json!({"type": "request", "id": 1, "command": {"type": "list_paired_clients"}});
    assert_eq!(ask(&mut app, request).await, None);
    assert!(fake.received.lock().unwrap().is_empty());
    rig.stop().await;
}

#[tokio::test]
async fn an_unauthenticated_device_gets_the_plain_rejection() {
    let (_fake, rig, mut app, first) = open(Behaviour::MismatchUnauthorized).await;
    assert!(
        matches!(first, ServerMessage::Rejected { error } if error.code == ErrorCode::Unauthorized)
    );
    assert_eq!(recv_text(&mut app).await, None);
    rig.stop().await;
}

/// The link has already given up on the device when the app asks: the answer must not wait
/// for a transport that is not coming back.
#[tokio::test]
async fn a_device_that_refused_the_link_is_rejected_at_once() {
    let fake = start(2, Behaviour::MismatchUnauthorized, Duration::from_millis(1)).await;
    let rig = Rig::start().await;
    let mut control = rig.control().await;
    let record: DeviceRecord = device_of(control.add("vps", &fake.url(), GOOD_CODE).await);
    control
        .status_where(&record.id, |status| {
            matches!(status, DeviceStatus::Unauthorized).then_some(())
        })
        .await;
    let (mut app, first) = rig.proxy(&record.id, &rig.token).await;
    assert!(
        matches!(first, ServerMessage::Rejected { error } if error.code == ErrorCode::Unauthorized)
    );
    assert_eq!(recv_text(&mut app).await, None);
    rig.stop().await;
}

#[tokio::test]
async fn a_mismatch_without_a_hello_stays_a_plain_rejection() {
    let (_fake, rig, mut app, first) = open(Behaviour::VersionMismatch).await;
    assert!(
        matches!(first, ServerMessage::Rejected { error } if error.code == ErrorCode::VersionMismatch)
    );
    assert_eq!(recv_text(&mut app).await, None);
    rig.stop().await;
}

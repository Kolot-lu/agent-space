//! Handshake, pairing and session lifetime.

use super::support::{
    assert_unauthorized, client, closed_within, daemon_key, device_connect, open_paired, pair_with,
    paired, permission_of, serve_remote,
};
use kas_domain::DevicePermission as Domain;
use kas_protocol::{
    ClientMessage, Command, CommandOutput, DevicePermission, ErrorCode, Outcome, PROTOCOL_VERSION,
    RequestId, ServerMessage,
};
use kas_remote::{ClientHandshake, DeviceKeys, HandshakeError};
use kas_server::testing::{connect, expect_success, recv_server, send_client, send_request};
use std::time::Duration;

#[tokio::test]
async fn paired_device_handshakes_and_runs_a_read() {
    let (_harness, _keys, mut opened) = open_paired(Domain::Full).await;
    assert_eq!(permission_of(&opened.welcome), Some(DevicePermission::Full));
    send_request(&mut opened.ws, RequestId(1), Command::ListProjects).await;
    match expect_success(&mut opened.ws, RequestId(1)).await {
        Outcome::Success {
            output: CommandOutput::Projects { .. },
        } => {}
        other => panic!("unexpected {other:?}"),
    }
}

#[tokio::test]
async fn unknown_and_revoked_keys_get_the_same_rejection() {
    let harness = serve_remote(None).await;
    let known = client(1);
    let stranger = client(2);
    paired(&harness, &known, Domain::Full).await;
    let unknown = device_connect(&harness, &stranger, daemon_key()).await;
    let unknown_text = assert_unauthorized(&unknown.err().expect("rejected"));
    harness
        .remote
        .revoke(&known.public_key())
        .await
        .expect("revoke");
    let revoked = device_connect(&harness, &known, daemon_key()).await;
    let revoked_text = assert_unauthorized(&revoked.err().expect("rejected"));
    assert_eq!(unknown_text, revoked_text);
}

#[tokio::test]
async fn proof_from_an_earlier_connection_is_rejected() {
    let harness = serve_remote(None).await;
    let keys = client(1);
    paired(&harness, &keys, Domain::Full).await;
    let first = device_connect(&harness, &keys, daemon_key())
        .await
        .expect("open");
    let mut ws = connect(&harness.url).await;
    let attempt = ClientHandshake::new(&keys, daemon_key()).expect("nonce");
    send_client(
        &mut ws,
        &ClientMessage::DeviceHello {
            protocol_version: PROTOCOL_VERSION,
            client_key: attempt.client_key().to_b64(),
            nonce_c: base64_of(&attempt.nonce_c()),
            client: "replay".into(),
        },
    )
    .await;
    assert!(matches!(
        recv_server(&mut ws).await,
        ServerMessage::DeviceChallenge { .. }
    ));
    send_client(&mut ws, &ClientMessage::DeviceProof { sig_c: first.proof }).await;
    assert_unauthorized(&recv_server(&mut ws).await);
}

fn base64_of(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[test]
fn client_refuses_an_unpinned_daemon_key() {
    let keys = client(1);
    let attempt = ClientHandshake::new(&keys, daemon_key()).expect("nonce");
    let other = DeviceKeys::from_seed(&[77; 32]).public_key();
    let result = attempt.prove(&other, &[1; 32], &[0; 64]);
    assert_eq!(result, Err(HandshakeError::WrongDaemon));
}

#[tokio::test]
async fn wrong_pair_code_is_rejected_and_codes_are_single_use() {
    let harness = serve_remote(None).await;
    let keys = client(1);
    let bad = pair_with(&harness, &keys, Domain::Full, Some("ZZZZZ-ZZZZZ".into())).await;
    assert_unauthorized(&bad);
    let code = harness.remote.create_code(Domain::ViewOnly, None).code;
    let ok = pair_with(&harness, &keys, Domain::Full, Some(code.clone())).await;
    assert!(matches!(ok, ServerMessage::PairAccepted { .. }));
    let again = pair_with(&harness, &client(2), Domain::Full, Some(code)).await;
    assert_unauthorized(&again);
}

#[tokio::test]
async fn pair_request_is_only_accepted_as_the_first_frame() {
    let (harness, _keys, mut opened) = open_paired(Domain::Full).await;
    let code = harness.remote.create_code(Domain::Full, None).code;
    send_client(
        &mut opened.ws,
        &ClientMessage::PairRequest {
            protocol_version: PROTOCOL_VERSION,
            code: kas_protocol::SensitiveString::new(code),
            client_key: client(5).public_key().to_b64(),
            client_name: "late".into(),
        },
    )
    .await;
    assert_eq!(harness.remote.list_clients().await.expect("list").len(), 1);
}

#[tokio::test]
async fn revoking_a_device_closes_its_live_session() {
    let (harness, keys, mut opened) = open_paired(Domain::Full).await;
    harness
        .remote
        .revoke(&keys.public_key())
        .await
        .expect("revoke");
    assert!(closed_within(&mut opened.ws, Duration::from_secs(5)).await);
}

#[tokio::test]
async fn token_hello_from_a_remote_peer_is_rejected_but_devices_still_work() {
    let peer = "192.0.2.7:5555".parse().expect("addr");
    let harness = serve_remote(Some(peer)).await;
    let mut ws = connect(&harness.url).await;
    send_client(
        &mut ws,
        &super::super::ws_client::hello("secret", PROTOCOL_VERSION),
    )
    .await;
    match recv_server(&mut ws).await {
        ServerMessage::Rejected { error } => assert_eq!(error.code, ErrorCode::Unauthorized),
        other => panic!("expected rejection, got {other:?}"),
    }
    let keys = client(1);
    paired(&harness, &keys, Domain::Full).await;
    device_connect(&harness, &keys, daemon_key())
        .await
        .expect("open");
}

//! Process identity surfaces in the UI handshake.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use kas_daemon::{compose, process_identity};
use kas_protocol::{ClientMessage, PROTOCOL_VERSION, ServerMessage};
use kas_server::testing::{connect, recv_server, send_client};

#[test]
fn process_identity_is_stable_within_process() {
    let first = process_identity();
    let second = process_identity();
    assert_eq!(first, second);
    assert!(first.contains('+'), "expected git+mtime:size, got {first}");
}

#[tokio::test]
async fn welcome_includes_process_identity() {
    let data = tempfile::tempdir().expect("data dir");
    let token = "build-id-token";
    let composed = compose(common::compose_options(&data, token))
        .await
        .expect("compose");
    let expected = process_identity();
    let (router, listener) = composed.into_router_and_listener();
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("serve");
    });

    let mut ws = connect(&format!("ws://{addr}/ui")).await;
    send_client(
        &mut ws,
        &ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            token: token.to_owned(),
            client: "kas-daemon-test".into(),
        },
    )
    .await;
    match recv_server(&mut ws).await {
        ServerMessage::Welcome {
            build_id: Some(id), ..
        } => assert_eq!(id, expected),
        other => panic!("expected welcome with build_id, got {other:?}"),
    }
}

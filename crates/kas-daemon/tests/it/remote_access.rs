//! Remote device access: bind policy, loopback-only endpoints and `kas pair`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use crate::common::{compose_options, spawn_router};
use axum::extract::ConnectInfo;
use kas_daemon::{PairCliArgs, compose, run_pair_io};
use std::net::SocketAddr;

#[tokio::test]
async fn non_loopback_bind_needs_allow_remote() {
    let data = tempfile::tempdir().expect("data");
    let mut options = compose_options(&data, "token");
    options.config.bind_addr = SocketAddr::from(([0, 0, 0, 0], 0));
    let Err(err) = compose(options).await else {
        panic!("compose must refuse a public bind");
    };
    let text = format!("{err:#}");
    assert!(text.contains("--allow-remote"), "unexpected error: {text}");
    assert!(
        !data.path().join("kas.db").exists(),
        "must fail before opening the store"
    );

    let mut options = compose_options(&data, "token");
    options.config.bind_addr = SocketAddr::from(([0, 0, 0, 0], 0));
    options.config.allow_remote = true;
    compose(options).await.expect("allowed with the flag");
}

#[tokio::test]
async fn mcp_refuses_a_non_loopback_peer() {
    let (_data, router, listener) = composed_mcp().await;
    let spoofed = SocketAddr::from(([192, 0, 2, 7], 4000));
    let remote_router = router.clone().layer(axum::Extension(ConnectInfo(spoofed)));
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, remote_router).await.expect("serve");
    });
    let status = reqwest::get(format!("http://{addr}/mcp"))
        .await
        .expect("request")
        .status();
    assert_eq!(status.as_u16(), 403);
}

#[tokio::test]
async fn mcp_still_answers_loopback_peers() {
    let (_data, router, listener) = composed_mcp().await;
    let addr = spawn_router(listener, router);
    let status = reqwest::get(format!("http://{addr}/mcp"))
        .await
        .expect("request")
        .status();
    assert_ne!(status.as_u16(), 403);
}

#[tokio::test]
async fn kas_pair_prints_a_code_and_fingerprint() {
    let data = tempfile::tempdir().expect("data");
    let composed = compose(compose_options(&data, "pair-token"))
        .await
        .expect("compose");
    assert!(data.path().join("device.key").is_file());
    let (router, listener) = composed.into_router_and_listener();
    let addr = spawn_router(listener, router);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run_pair_io(
        PairCliArgs {
            bind: addr,
            token: Some("pair-token".into()),
            data_dir: Some(data.path().to_path_buf()),
            view_only: true,
            name: Some("phone".into()),
        },
        &mut out,
        &mut err,
    )
    .await;
    let text = String::from_utf8_lossy(&out).into_owned();
    assert_eq!(code, 0, "stderr={}", String::from_utf8_lossy(&err));
    let code_line = text.lines().next().expect("first line");
    let shown = code_line.strip_prefix("Pairing code: ").expect("prefix");
    assert_eq!(shown.len(), 11);
    assert_eq!(shown.as_bytes()[5], b'-');
    assert!(text.contains("Permission:   view only"));
    assert!(text.contains("Fingerprint:  "));
    assert!(text.contains("kas://pair?code="));
}

/// Composes a daemon and returns its data dir, router and bound listener.
async fn composed_mcp() -> (tempfile::TempDir, axum::Router, tokio::net::TcpListener) {
    let data = tempfile::tempdir().expect("data");
    let composed = compose(compose_options(&data, "token"))
        .await
        .expect("compose");
    let (router, listener) = composed.into_router_and_listener();
    (data, router, listener)
}

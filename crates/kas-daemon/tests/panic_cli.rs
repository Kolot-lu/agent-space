//! `kas panic` against a live `/ui` server (fake provider, empty queue).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::testing::FakeConnector;
use kas_daemon::{PanicCliArgs, run_panic_cli_io};
use kas_server::testing::serve_ui;
use std::io::Cursor;
use std::sync::Arc;

#[tokio::test]
async fn panic_yes_empty_report_is_ok() {
    let harness = serve_ui("good-token", Arc::new(FakeConnector::new())).await;
    let mut input = Cursor::new(Vec::new());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run_panic_cli_io(
        PanicCliArgs {
            bind: harness.addr,
            token: Some("good-token".into()),
            data_dir: None,
            yes: true,
        },
        &mut input,
        &mut out,
        &mut err,
        false,
    )
    .await;
    assert_eq!(code, 0, "stderr={}", String::from_utf8_lossy(&err));
    let text = String::from_utf8_lossy(&out).to_ascii_lowercase();
    assert!(
        text.contains("nothing to stop"),
        "stdout should mention nothing to stop, got: {text}"
    );
}

#[tokio::test]
async fn panic_wrong_token_exits_protocol() {
    let harness = serve_ui("good-token", Arc::new(FakeConnector::new())).await;
    let mut input = Cursor::new(Vec::new());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run_panic_cli_io(
        PanicCliArgs {
            bind: harness.addr,
            token: Some("wrong-token".into()),
            data_dir: None,
            yes: true,
        },
        &mut input,
        &mut out,
        &mut err,
        false,
    )
    .await;
    assert_eq!(code, 2, "stderr={}", String::from_utf8_lossy(&err));
}

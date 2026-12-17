//! `kas panic` against a live `/ui` server (fake provider, empty queue).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::testing::FakeConnector;
use kas_daemon::{PanicCliArgs, run_panic_cli_io};
use kas_server::testing::serve_ui;
use std::io::Cursor;
use std::sync::Arc;

async fn run_panic_with_token(token: &str) -> (u8, String, String) {
    let harness = serve_ui("good-token", Arc::new(FakeConnector::new())).await;
    let mut input = Cursor::new(Vec::new());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run_panic_cli_io(
        PanicCliArgs {
            bind: harness.addr,
            token: Some(token.into()),
            data_dir: None,
            yes: true,
        },
        &mut input,
        &mut out,
        &mut err,
        false,
    )
    .await;
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

#[tokio::test]
async fn panic_yes_empty_report_is_ok() {
    let (code, out, err) = run_panic_with_token("good-token").await;
    assert_eq!(code, 0, "stderr={err}");
    let text = out.to_ascii_lowercase();
    assert!(
        text.contains("nothing to stop"),
        "stdout should mention nothing to stop, got: {text}"
    );
}

#[tokio::test]
async fn panic_wrong_token_exits_protocol() {
    let (code, _out, err) = run_panic_with_token("wrong-token").await;
    assert_eq!(code, 2, "stderr={err}");
}

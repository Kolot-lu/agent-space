//! [`CliProviderAuth`](kas_providers::CliProviderAuth) against fixture login scripts (no real login).
//! The fixtures are shell scripts, so these tests run on unix only.
#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AppError, CancelFlag, ProviderAuth};
use kas_domain::ProviderId;
use kas_providers::CliProviderAuth;
use std::path::PathBuf;
use std::time::Duration;

#[tokio::test]
async fn fake_cli_prints_url_then_waits() {
    let script = fixture("print_url_then_wait.sh");
    let auth = CliProviderAuth::new(crate::common::spawner()).with_url_wait(Duration::from_secs(2));
    let cancel = CancelFlag::new();
    let started = auth
        .start_sign_in(&provider("cursor"), &script, cancel.clone())
        .await
        .expect("start");
    assert_eq!(
        started.login_url.as_deref(),
        Some("https://cursor.com/loginDeepControl?challenge=PLACEHOLDER")
    );
    cancel.cancel();
}

#[tokio::test]
async fn timeout_without_url_returns_terminal_hint() {
    let script = fixture("print_nothing_then_wait.sh");
    let auth =
        CliProviderAuth::new(crate::common::spawner()).with_url_wait(Duration::from_millis(200));
    let cancel = CancelFlag::new();
    let err = auth
        .start_sign_in(&provider("claude"), &script, cancel)
        .await
        .expect_err("timeout");
    match err {
        AppError::Provider(message) => {
            assert!(message.contains("terminal"), "{message}");
            assert!(message.contains("auth login"), "{message}");
        }
        other => panic!("expected Provider, got {other:?}"),
    }
}

#[tokio::test]
async fn keeps_draining_so_cli_exits_zero_after_url() {
    let script = fixture("print_url_then_exit.sh");
    let auth = CliProviderAuth::new(crate::common::spawner()).with_url_wait(Duration::from_secs(2));
    let cancel = CancelFlag::new();
    let started = auth
        .start_sign_in(&provider("cursor"), &script, cancel)
        .await
        .expect("start");
    assert!(started.login_url.is_some());
    let code = auth.wait_login_exit().await.expect("exit");
    assert_eq!(code, Some(0), "child must exit 0, not die on SIGPIPE");
}

fn provider(id: &str) -> ProviderId {
    ProviderId::new(id).expect("id")
}

fn fixture(name: &str) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("auth");
    path.push(name);
    path
}

//! `KAS_SECRETS_BACKEND` is checked when the daemon starts.

#![allow(clippy::expect_used)]

use std::time::Duration;
use tokio::process::Command;

#[tokio::test]
async fn serve_refuses_an_unknown_secrets_backend() {
    let data = tempfile::tempdir().expect("data dir");
    let run = Command::new(env!("CARGO_BIN_EXE_kas"))
        .args(["serve", "--bind", "127.0.0.1:0", "--data-dir"])
        .arg(data.path())
        .env("KAS_SECRETS_BACKEND", "vault")
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(Duration::from_secs(30), run)
        .await
        .expect("the daemon must exit")
        .expect("run kas");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("KAS_SECRETS_BACKEND"), "{stderr}");
    assert!(stderr.contains("`file`"), "{stderr}");
    assert!(!data.path().join("kas.db").exists());
}

//! `KAS_SECRETS_BACKEND` is checked when the daemon starts.

#![allow(clippy::expect_used)]

use crate::common::test_kas;
use std::time::Duration;

#[tokio::test]
async fn serve_refuses_an_unknown_secrets_backend() {
    let data = tempfile::tempdir().expect("data dir");
    // The helper selects the file vault; this test replaces it with a value the daemon refuses.
    let run = test_kas()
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

#[test]
fn a_test_daemon_never_opens_the_keychain() {
    let command = test_kas();
    let backend = command
        .as_std()
        .get_envs()
        .find(|(name, _)| name.to_str() == Some("KAS_SECRETS_BACKEND"));
    assert_eq!(backend.and_then(|(_, value)| value?.to_str()), Some("file"));
}

#[test]
fn no_test_starts_the_binary_around_the_helper() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut folders = vec![tests];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("read tests") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap_or_default();
            // Split so that this file does not match itself.
            let binary = concat!("CARGO_BIN_", "EXE_kas\"");
            let allowed = path.ends_with("common/kas_bin.rs");
            assert!(allowed || !source.contains(binary), "{}", path.display());
        }
    }
}

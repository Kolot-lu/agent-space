#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
#![cfg(unix)]

use super::smoke::smoke_with_timeout;
use super::{Version, smoke_test};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn script(dir: &tempfile::TempDir, body: &str) -> PathBuf {
    let path = dir.path().join(".kas.new");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[tokio::test]
async fn accepts_the_expected_version_token() {
    let dir = tempfile::tempdir().unwrap();
    let path = script(&dir, "echo 'kas 1.2.3 (abc123)'");
    smoke_test(&path, &v("1.2.3")).await.unwrap();
}

#[tokio::test]
async fn matches_the_token_not_a_substring() {
    let dir = tempfile::tempdir().unwrap();
    let path = script(&dir, "echo 'kas 1.2.30'");
    assert!(smoke_test(&path, &v("1.2.3")).await.is_err());
}

#[tokio::test]
async fn rejects_a_wrong_version_and_a_failing_exit() {
    let dir = tempfile::tempdir().unwrap();
    let path = script(&dir, "echo 'kas 9.9.9'");
    assert!(smoke_test(&path, &v("1.2.3")).await.is_err());
    let path = script(&dir, "echo 'kas 1.2.3'; exit 3");
    assert!(smoke_test(&path, &v("1.2.3")).await.is_err());
}

#[tokio::test]
async fn a_missing_binary_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        smoke_test(&dir.path().join("nope"), &v("1.2.3"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_hanging_binary_times_out_and_is_killed() {
    let dir = tempfile::tempdir().unwrap();
    let path = script(&dir, "sleep 30");
    let started = Instant::now();
    let result = smoke_with_timeout(&path, &v("1.2.3"), Duration::from_millis(300)).await;
    assert!(result.is_err());
    assert!(started.elapsed() < Duration::from_secs(10));
}

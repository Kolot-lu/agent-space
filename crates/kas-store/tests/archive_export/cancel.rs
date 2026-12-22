#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::support::*;
use kas_app::ports::CancelFlag;
use kas_app::{AppError, ArchiveSink};
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_mid_export_stops_the_writer() {
    let seeded = seed().await;
    let path = seeded.dir.path().join("cancelled.agentspace");
    let cancel = CancelFlag::new();
    let progress = |_| cancel.cancel();
    let err = seeded
        .store
        .archive_writer()
        .write_cancellable(&plan(&seeded, &path, all()), &progress, &cancel)
        .await
        .expect_err("cancelled");
    assert!(matches!(err, AppError::Cancelled(_)), "{err}");
    let size = std::fs::metadata(&path)
        .map(|meta| meta.len())
        .expect("part");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(std::fs::metadata(&path).expect("part").len(), size);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_flag_that_is_never_set_changes_nothing() {
    let seeded = seed().await;
    let path = seeded.dir.path().join("whole.agentspace");
    let manifest = seeded
        .store
        .archive_writer()
        .write_cancellable(&plan(&seeded, &path, all()), &|_| {}, &CancelFlag::new())
        .await
        .expect("write");
    assert_eq!(manifest.projects.len(), 1);
}

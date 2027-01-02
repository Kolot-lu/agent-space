//! Check, download, verify, apply: the real adapters against a local release feed.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::feed_server::{self, FeedServer, Files, key, release, release_of};
use crate::common::compose_options;
use kas_app::ReleaseFeed;
use kas_app::{UpdateOutcome, UpdatePhase, UpdateStatus};
use kas_daemon::{Composed, HttpReleaseFeed, UpdateOptions, compose};
use std::path::PathBuf;

pub(crate) const CURRENT: &str = "1.1.0";
pub(crate) const NEXT: &str = "1.2.0";
const OLD_BINARY: &str = "#!/bin/sh\necho old\n";

pub(crate) struct Rig {
    pub(crate) composed: Composed,
    pub(crate) feed: FeedServer,
    pub(crate) exe: PathBuf,
    pub(crate) triple: String,
    pub(crate) data: tempfile::TempDir,
    _exe_dir: tempfile::TempDir,
}

impl Rig {
    pub(crate) fn staged(&self) -> PathBuf {
        self.exe.with_file_name(".kas.new")
    }

    pub(crate) fn previous(&self) -> PathBuf {
        self.exe.with_file_name("kas.prev")
    }

    /// A failed download leaves neither the staged binary nor the download folder behind.
    pub(crate) fn assert_nothing_staged(&self) {
        assert!(!self.staged().exists());
        assert!(!self.data.path().join("updates").join(NEXT).exists());
    }
}

pub(crate) fn options_for(
    feed_base: Option<String>,
    exe: PathBuf,
    signer_seed: u8,
) -> UpdateOptions {
    let mut options = UpdateOptions::disabled();
    options.feed_base = feed_base;
    CURRENT.clone_into(&mut options.version);
    options.keys = vec![key(signer_seed).verifying_key().to_bytes(), [0; 32]];
    options.exe = Some(exe);
    options.health_delay = std::time::Duration::from_millis(20);
    options
}

/// A composed daemon whose "installed binary" is a script in a temp folder.
pub(crate) async fn rig(files: Files) -> Rig {
    let feed = feed_server::start(files).await;
    let exe_dir = tempfile::tempdir().expect("exe dir");
    let exe = exe_dir.path().join("kas");
    std::fs::write(&exe, OLD_BINARY).expect("old binary");
    let data = tempfile::tempdir().expect("data dir");
    let options = options_for(Some(feed.base.clone()), exe.clone(), 1);
    let triple = options.triple.clone();
    let mut compose_opts = compose_options(&data, "token");
    compose_opts.config = compose_opts.config.with_update(options);
    let composed = compose(compose_opts).await.expect("compose");
    Rig {
        composed,
        feed,
        exe,
        triple,
        data,
        _exe_dir: exe_dir,
    }
}

pub(crate) fn good_release(triple: &str) -> Files {
    release(NEXT, triple, &key(1))
}

pub(crate) async fn check(rig: &Rig) -> UpdateStatus {
    rig.composed.update.service.check().await.expect("check")
}

fn triple() -> String {
    UpdateOptions::disabled().triple
}

#[tokio::test]
async fn a_signed_newer_release_is_downloaded_and_made_ready() {
    let rig = rig(good_release(&triple())).await;
    let status = check(&rig).await;
    assert_eq!(status.phase, UpdatePhase::Ready);
    assert_eq!(status.available.as_deref(), Some(NEXT));
    assert!(status.can_install);
    assert!(status.last_check_at.is_some());
    assert!(
        rig.staged().is_file(),
        "the staged binary sits next to the executable"
    );
}

fn assert_failed(status: &UpdateStatus) {
    let result = status.last_result.as_ref().expect("a failed result");
    assert!(
        matches!(result.outcome, UpdateOutcome::Failed { .. }),
        "{result:?}"
    );
}

fn assert_untrusted(status: &UpdateStatus) {
    let error = status.error.as_deref();
    assert!(
        error.is_some_and(|e| e.starts_with("release signature check failed")),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_missing_manifest_is_not_an_error() {
    let mut files = good_release(&triple());
    files.missing_manifest = true;
    let rig = rig(files).await;
    let status = check(&rig).await;
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(status.available, None);
    assert_eq!(status.error, None);
    assert!(status.last_check_at.is_some());
}

#[tokio::test]
async fn the_same_or_an_older_release_is_not_offered() {
    let files = release(CURRENT, &triple(), &key(1));
    let rig = rig(files).await;
    let status = check(&rig).await;
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(status.available, None);
}

#[tokio::test]
async fn a_checksum_list_signed_by_another_key_is_refused() {
    let rig = rig(release(NEXT, &triple(), &key(9))).await;
    let status = check(&rig).await;
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(status.available, None);
    assert_eq!(status.last_result, None);
    assert_untrusted(&status);
    assert!(!rig.staged().exists());
    let feed = HttpReleaseFeed::new(
        &rig.feed.base,
        vec![key(1).verifying_key().to_bytes()],
        &rig.triple,
        rig.exe.clone(),
        rig.data.path().to_path_buf(),
    )
    .expect("feed");
    let err = feed.latest_after(CURRENT).await.expect_err("bad signature");
    assert!(err.to_string().contains("signature"), "{err}");
}

#[tokio::test]
async fn a_wrong_archive_hash_ends_in_failed_and_cleans_up() {
    let mut files = good_release(&triple());
    // Flip the first digit of the hash only; the file name must stay intact.
    files.sums[0] = if files.sums[0] == b'0' { b'1' } else { b'0' };
    files.signature = {
        use ed25519_dalek::Signer;
        key(1).sign(&files.sums).to_bytes().to_vec()
    };
    let rig = rig(files).await;
    let status = check(&rig).await;
    assert_eq!(status.phase, UpdatePhase::Available);
    assert_failed(&status);
    rig.assert_nothing_staged();
}

#[tokio::test]
async fn an_oversized_archive_is_refused_while_downloading() {
    let mut files = good_release(&triple());
    files.endless_archive = true;
    let rig = rig(files).await;
    let status = check(&rig).await;
    assert_failed(&status);
    assert!(status.error.expect("error").contains("too large"));
    rig.assert_nothing_staged();
}

#[tokio::test]
async fn an_oversized_checksum_list_is_refused() {
    let mut files = good_release(&triple());
    files.sums = vec![b'x'; 70 * 1024];
    let rig = rig(files).await;
    let status = check(&rig).await;
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert_eq!(status.available, None);
    assert_untrusted(&status);
}

#[tokio::test]
async fn a_binary_that_reports_another_version_fails_the_smoke_test() {
    let files = release_of(
        NEXT,
        &triple(),
        &key(1),
        feed_server::archive_with_binary("9.9.9"),
    );
    let rig = rig(files).await;
    let status = check(&rig).await;
    assert_failed(&status);
    assert!(!rig.staged().exists());
}

#[tokio::test]
async fn a_development_build_reports_why_it_cannot_install() {
    let data = tempfile::tempdir().expect("data");
    let composed = compose(compose_options(&data, "token"))
        .await
        .expect("compose");
    let status = composed.update.service.status();
    assert!(!status.can_install);
    assert_eq!(
        status.cannot_install,
        Some(kas_app::CannotInstall::DevBuild)
    );
    assert!(
        status
            .cannot_install_reason
            .expect("reason")
            .contains("development"),
    );
    assert_eq!(status.phase, UpdatePhase::Idle);
}

#[tokio::test]
async fn apply_swaps_the_binary_keeps_the_old_one_and_asks_for_a_restart() {
    let rig = rig(good_release(&triple())).await;
    assert_eq!(check(&rig).await.phase, UpdatePhase::Ready);
    let status = rig
        .composed
        .update
        .service
        .apply(NEXT, false)
        .await
        .expect("apply");
    assert_eq!(status.phase, UpdatePhase::Applying);
    assert!(std::fs::read_to_string(&rig.exe).unwrap().contains(NEXT));
    assert_eq!(std::fs::read_to_string(rig.previous()).unwrap(), OLD_BINARY);
    assert!(rig.composed.update.restart.is_requested());
    assert!(rig.composed.shutdown.is_requested());
    let record = std::fs::read_to_string(rig.data.path().join(kas_daemon::STATE_FILE)).unwrap();
    assert!(record.contains("\"phase\": \"applying\""), "{record}");
    assert!(record.contains(&format!("\"to\": \"{NEXT}\"")), "{record}");
}

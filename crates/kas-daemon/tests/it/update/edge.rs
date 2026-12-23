//! Edge cases of the update flow: cut connections, a leftover previous binary, two daemons on one
//! executable, a symlinked executable and a record this build cannot read.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::flow::{NEXT, Rig, check, good_release, options_for, rig};
use crate::common::compose_options;
use kas_app::{StartupAction, UpdateOutcome, UpdatePhase};
use kas_daemon::{STATE_FILE, UpdateOptions, begin_update, compose};

fn triple() -> String {
    UpdateOptions::disabled().triple
}

#[tokio::test]
async fn a_connection_cut_mid_download_fails_and_deletes_the_staged_files() {
    let mut files = good_release(&triple());
    files.truncated_archive = true;
    let rig = rig(files).await;
    let status = check(&rig).await;
    let result = status.last_result.expect("a failed result");
    assert!(
        matches!(result.outcome, UpdateOutcome::Failed { .. }),
        "{result:?}"
    );
    assert_ne!(status.phase, UpdatePhase::Ready);
    rig.assert_nothing_staged();
}

#[tokio::test]
async fn an_older_previous_binary_is_replaced_by_the_swap() {
    let rig = rig(good_release(&triple())).await;
    std::fs::write(rig.previous(), "#!/bin/sh\necho ancient\n").unwrap();
    let before = std::fs::read(&rig.exe).unwrap();
    assert_eq!(check(&rig).await.phase, UpdatePhase::Ready);
    rig.composed
        .update
        .service
        .apply(NEXT, false)
        .await
        .expect("apply");
    assert_eq!(std::fs::read(rig.previous()).unwrap(), before);
    assert!(std::fs::read_to_string(&rig.exe).unwrap().contains(NEXT));
}

/// Two daemons (two data folders) on one executable; the first has applied the update.
async fn second_daemon_after_the_first_applied()
-> (Rig, kas_daemon::Composed, Vec<u8>, tempfile::TempDir) {
    let first = rig(good_release(&triple())).await;
    let data = tempfile::tempdir().expect("second data dir");
    let mut compose_opts = compose_options(&data, "token");
    let options = options_for(Some(first.feed.base.clone()), first.exe.clone(), 1);
    compose_opts.config = compose_opts.config.with_update(options);
    let second = compose(compose_opts).await.expect("second daemon");
    let old = std::fs::read(&first.exe).unwrap();
    assert_eq!(check(&first).await.phase, UpdatePhase::Ready);
    second.update.service.check().await.expect("second check");
    first
        .composed
        .update
        .service
        .apply(NEXT, false)
        .await
        .expect("first apply");
    assert_ne!(std::fs::read(&first.exe).unwrap(), old);
    (first, second, old, data)
}

#[tokio::test]
async fn a_second_daemon_on_the_same_executable_does_not_swap_again() {
    let (_first, second, _old, _data) = Box::pin(second_daemon_after_the_first_applied()).await;
    // The staged file is gone: the second daemon has nothing left to swap in.
    let result = second.update.service.apply(NEXT, false).await;
    assert!(result.is_err(), "{result:?}");
    assert!(!second.update.restart.is_requested());
}

/// The second daemon's failed swap must not put the previous binary back over the executable the
/// first daemon has just updated.
#[tokio::test]
async fn a_failed_swap_on_a_second_daemon_leaves_the_first_update_in_place() {
    let (first, second, old, _data) = Box::pin(second_daemon_after_the_first_applied()).await;
    let swapped = std::fs::read(&first.exe).unwrap();
    let status = second.update.service.status();
    let _ = second.update.service.apply(NEXT, false).await;
    let result = second.update.service.status().last_result;
    assert!(
        matches!(
            result.map(|result| result.outcome),
            Some(UpdateOutcome::Failed { .. })
        ),
        "the failed swap is reported ({:?})",
        status.phase
    );
    assert_eq!(std::fs::read(&first.exe).unwrap(), swapped);
    assert_eq!(std::fs::read(first.previous()).unwrap(), old);
}

#[cfg(unix)]
#[test]
fn an_executable_reached_through_a_symlink_swaps_the_target() {
    let dir = tempfile::tempdir().expect("dir");
    let target = dir.path().join("real-kas");
    std::fs::write(&target, "binary").unwrap();
    let link = dir.path().join("kas");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let options = options_for(None, link, 1);
    assert_eq!(
        options.exe_path().canonicalize().unwrap(),
        target.canonicalize().unwrap()
    );
    assert_eq!(options.exe_path(), target.canonicalize().unwrap());
}

#[tokio::test]
async fn a_state_file_in_an_unknown_format_is_ignored_and_left_alone() {
    let data = tempfile::tempdir().expect("data");
    let path = data.path().join(STATE_FILE);
    let text = r#"{"format":99,"from":"1.1.0","to":"1.2.0","phase":"applying","attempts":0}"#;
    std::fs::write(&path, text).unwrap();
    assert_eq!(begin_update(data.path()).await, StartupAction::Normal);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
}

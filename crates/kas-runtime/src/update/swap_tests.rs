#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::swap::UpdateLock;
use super::{LOCK_STALE_AFTER, Os, can_install, cleanup_after_start, rollback, swap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

fn setup(os: Os) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join(os.exe_name());
    fs::write(&exe, "OLD").unwrap();
    fs::write(super::staged_path(&exe, os), "NEW").unwrap();
    (dir, exe)
}

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn unix_swap_keeps_the_previous_copy() {
    let (dir, exe) = setup(Os::Unix);
    swap(&exe, Os::Unix).unwrap();
    assert_eq!(text(&exe), "NEW");
    assert_eq!(text(&dir.path().join("kas.prev")), "OLD");
    assert!(!dir.path().join(".kas.new").exists());
    assert!(
        !dir.path().join(".kas-update.lock").exists(),
        "lock is released"
    );
}

#[test]
fn windows_swap_replaces_an_older_previous_copy() {
    let (dir, exe) = setup(Os::Windows);
    fs::write(dir.path().join("kas.prev.exe"), "OLDER").unwrap();
    swap(&exe, Os::Windows).unwrap();
    assert_eq!(text(&exe), "NEW");
    assert_eq!(text(&dir.path().join("kas.prev.exe")), "OLD");
    assert!(!dir.path().join(".kas.new.exe").exists());
}

#[test]
fn swap_without_a_staged_file_changes_nothing() {
    let (dir, exe) = setup(Os::Unix);
    fs::remove_file(dir.path().join(".kas.new")).unwrap();
    assert!(swap(&exe, Os::Unix).is_err());
    assert_eq!(text(&exe), "OLD");
    assert!(!dir.path().join("kas.prev").exists());
}

#[test]
fn unix_rollback_puts_the_previous_binary_back() {
    let (dir, exe) = setup(Os::Unix);
    swap(&exe, Os::Unix).unwrap();
    rollback(&exe, Os::Unix).unwrap();
    assert_eq!(text(&exe), "OLD");
    assert!(!dir.path().join("kas.prev").exists());
    assert!(
        rollback(&exe, Os::Unix).is_err(),
        "nothing left to roll back to"
    );
}

#[test]
fn windows_rollback_sets_the_bad_binary_aside_until_next_start() {
    let (dir, exe) = setup(Os::Windows);
    swap(&exe, Os::Windows).unwrap();
    rollback(&exe, Os::Windows).unwrap();
    assert_eq!(text(&exe), "OLD");
    assert_eq!(text(&dir.path().join("kas.bad.exe")), "NEW");
    cleanup_after_start(&exe);
    assert!(!dir.path().join("kas.bad.exe").exists());
    cleanup_after_start(&exe);
}

#[cfg(unix)]
#[test]
fn a_symlinked_exe_swaps_the_target() {
    let (dir, exe) = setup(Os::Unix);
    let links = tempfile::tempdir().unwrap();
    let link = links.path().join("kas");
    std::os::unix::fs::symlink(&exe, &link).unwrap();
    swap(&link, Os::Unix).unwrap();
    assert_eq!(text(&exe), "NEW");
    assert_eq!(text(&dir.path().join("kas.prev")), "OLD");
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        super::resolve_exe(&link).unwrap(),
        fs::canonicalize(&exe).unwrap()
    );
    assert!(!links.path().join("kas.prev").exists());
}

#[test]
fn a_held_lock_blocks_the_swap() {
    let (dir, exe) = setup(Os::Unix);
    let held = UpdateLock::acquire(dir.path()).unwrap();
    assert!(swap(&exe, Os::Unix).is_err());
    assert!(rollback(&exe, Os::Unix).is_err());
    assert_eq!(text(&exe), "OLD");
    drop(held);
    swap(&exe, Os::Unix).unwrap();
}

#[test]
fn a_stale_lock_is_taken_over() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(".kas-update.lock");
    fs::write(&path, "999999").unwrap();
    assert!(
        UpdateLock::acquire(dir.path()).is_err(),
        "a fresh lock is respected"
    );
    let old = SystemTime::now() - LOCK_STALE_AFTER - Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let lock = UpdateLock::acquire(dir.path()).unwrap();
    assert!(path.exists());
    drop(lock);
    assert!(!path.exists());
}

#[test]
fn can_install_reports_a_writable_folder() {
    let (dir, exe) = setup(Os::Unix);
    assert!(can_install(&exe).is_ok());
    assert!(!dir.path().read_dir().unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".kas-write-test")
    }));
}

#[cfg(unix)]
#[test]
fn can_install_explains_a_read_only_folder() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, exe) = setup(Os::Unix);
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();
    let result = can_install(&exe);
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
    // root ignores directory permissions
    if let Err(reason) = result {
        assert!(reason.contains("package manager"), "{reason}");
    }
    assert_eq!(
        super::previous_path(&exe, Os::Unix),
        dir.path().join("kas.prev")
    );
}

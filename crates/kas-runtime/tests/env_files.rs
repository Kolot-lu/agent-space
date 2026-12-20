//! Integration tests for [`FsEnvFiles`] on temporary git repositories.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::AppError;
use kas_app::ports::EnvFiles;
use kas_runtime::FsEnvFiles;
use kas_runtime::testing::{git_out, init_unborn_git_repo, write_file};
use std::path::{Path, PathBuf};
use tempfile::{TempDir, tempdir};

fn git(cwd: &Path, args: &[&str]) -> String {
    git_out(cwd, args)
}

fn empty_repo() -> TempDir {
    let dir = tempdir().expect("tempdir");
    init_unborn_git_repo(dir.path());
    dir
}

fn repo_with_tracked_env() -> TempDir {
    let dir = empty_repo();
    write_file(dir.path(), ".env", "ROOT=fake-root\n");
    write_file(dir.path(), ".env.local", "LOCAL=fake-local\n");
    git(dir.path(), &["add", ".env"]);
    git(dir.path(), &["commit", "-m", "env"]);
    dir
}

#[tokio::test]
async fn find_scans_root_and_first_level_and_skips_vendor_dirs() {
    let dir = empty_repo();
    write_file(dir.path(), ".env", "ROOT=fake-root\n");
    write_file(dir.path(), ".env.test", "TEST=fake-test\n");
    write_file(dir.path(), ".env.example", "EX=fake-ex\n");
    write_file(dir.path(), "api/.env", "API=fake-api\n");
    write_file(dir.path(), "api/nested/.env", "NEST=fake-nest\n");
    write_file(dir.path(), "node_modules/.env", "SKIP=fake-skip\n");
    write_file(dir.path(), "target/.env", "SKIP=fake-skip\n");
    write_file(dir.path(), "vendor/.env", "SKIP=fake-skip\n");
    write_file(dir.path(), ".git/.env", "SKIP=fake-skip\n");

    let found = FsEnvFiles::new().find(dir.path()).await.expect("find");
    let paths: Vec<PathBuf> = found.iter().map(|file| file.relative.clone()).collect();
    assert_eq!(
        paths,
        vec![
            PathBuf::from(".env"),
            PathBuf::from(".env.example"),
            PathBuf::from(".env.test"),
            PathBuf::from("api/.env"),
        ]
    );
    let example = found
        .iter()
        .find(|file| file.relative == Path::new(".env.example"))
        .expect("example");
    assert!(example.example);
    assert!(!example.tracked);
}

#[tokio::test]
async fn find_marks_tracked_files() {
    let dir = repo_with_tracked_env();
    let found = FsEnvFiles::new().find(dir.path()).await.expect("find");
    let tracked = found
        .iter()
        .find(|file| file.relative == Path::new(".env"))
        .expect("tracked");
    let local = found
        .iter()
        .find(|file| file.relative == Path::new(".env.local"))
        .expect("local");
    assert!(tracked.tracked);
    assert!(!local.tracked);
}

#[tokio::test]
async fn read_parses_pairs_and_skips_empty_values() {
    let dir = empty_repo();
    write_file(dir.path(), ".env", "TOKEN=fake-token\nEMPTY=\n# comment\n");

    let parsed = FsEnvFiles::new()
        .read(dir.path(), Path::new(".env"))
        .await
        .expect("read");
    assert_eq!(parsed.pairs.len(), 1);
    assert_eq!(parsed.pairs[0].0, "TOKEN");
    assert_eq!(parsed.pairs[0].1.expose(), "fake-token");
    assert_eq!(parsed.skipped_lines, 1);
}

#[tokio::test]
async fn delete_removes_untracked_and_refuses_tracked_or_escape() {
    let dir = repo_with_tracked_env();
    let files = FsEnvFiles::new();

    files
        .delete(dir.path(), Path::new(".env.local"))
        .await
        .expect("delete untracked");
    assert!(!dir.path().join(".env.local").is_file());

    let tracked = files
        .delete(dir.path(), Path::new(".env"))
        .await
        .expect_err("tracked");
    assert!(matches!(tracked, AppError::Validation(_)));
    assert!(dir.path().join(".env").is_file());

    let escape = files
        .delete(dir.path(), Path::new("../outside.env"))
        .await
        .expect_err("escape");
    assert!(matches!(escape, AppError::Validation(_)));
}

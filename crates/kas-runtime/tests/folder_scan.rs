//! Integration tests for [`GitFolderScanner`] on temporary directories only.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::FolderScanner;
use kas_runtime::GitFolderScanner;
use kas_runtime::testing::{init_git_repo, init_unborn_git_repo, run_in};
use std::fs;
use std::path::Path;

fn scanner() -> GitFolderScanner {
    GitFolderScanner::new()
}

async fn scan(path: &Path) -> kas_app::FolderScan {
    scanner().scan(path).await.expect("scan")
}

#[tokio::test]
async fn plain_folder() {
    let dir = tempfile::tempdir().unwrap();
    let result = scan(dir.path()).await;
    assert!(!result.root_is_repo);
    assert_eq!(result.repos.len(), 0);
    assert!(!result.has_other_files);
}

#[tokio::test]
async fn root_repo_born_and_unborn() {
    let born = tempfile::tempdir().unwrap();
    init_git_repo(born.path());
    let born_scan = scan(born.path()).await;
    assert!(born_scan.root_is_repo && born_scan.repos[0].has_commits);
    assert_eq!(born_scan.repos[0].default_branch.as_deref(), Some("main"));

    let unborn = tempfile::tempdir().unwrap();
    init_unborn_git_repo(unborn.path());
    let unborn_scan = scan(unborn.path()).await;
    assert!(unborn_scan.root_is_repo && !unborn_scan.repos[0].has_commits);
    assert_eq!(unborn_scan.repos[0].default_branch.as_deref(), Some("main"));
}

#[tokio::test]
async fn nested_repos_and_docs() {
    let dir = tempfile::tempdir().unwrap();
    init_git_repo(&dir.path().join("backend"));
    init_git_repo(&dir.path().join("frontend"));
    fs::write(dir.path().join("NOTES.md"), "docs\n").unwrap();
    let result = scan(dir.path()).await;
    assert!(!result.root_is_repo);
    assert_eq!(result.repos.len(), 2);
    assert!(result.has_other_files);
    assert!(result.repos[0].path < result.repos[1].path);
}

#[tokio::test]
async fn ignores_node_modules_hidden_and_depth4() {
    let dir = tempfile::tempdir().unwrap();
    init_git_repo(&dir.path().join("node_modules").join("pkg"));
    init_git_repo(&dir.path().join(".hidden").join("repo"));
    init_git_repo(&dir.path().join("a").join("b").join("c").join("d"));
    let result = scan(dir.path()).await;
    assert_eq!(result.repos.len(), 0);
}

#[cfg(unix)]
#[tokio::test]
async fn symlink_loop_does_not_hang() {
    let dir = tempfile::tempdir().unwrap();
    let loop_path = dir.path().join("loop");
    std::os::unix::fs::symlink(dir.path(), &loop_path).expect("symlink");
    fs::write(dir.path().join("file.txt"), "x").unwrap();
    let result = scan(dir.path()).await;
    assert!(result.has_other_files);
    assert_eq!(result.repos.len(), 0);
}

#[cfg(unix)]
#[tokio::test]
async fn symlink_root_resolves_to_canonical_target() {
    let target = tempfile::tempdir().unwrap();
    init_git_repo(target.path());
    let link_parent = tempfile::tempdir().unwrap();
    let link = link_parent.path().join("project-link");
    std::os::unix::fs::symlink(target.path(), &link).expect("symlink root");
    let result = scan(&link).await;
    let canonical = fs::canonicalize(target.path()).unwrap();
    assert_eq!(result.root, canonical);
    assert!(result.root_is_repo);
    assert_eq!(result.repos.len(), 1);
    assert_eq!(result.repos[0].path, canonical);
}

#[tokio::test]
async fn strips_https_credentials() {
    let dir = tempfile::tempdir().unwrap();
    init_git_repo(dir.path());
    run_in(
        dir.path(),
        &[
            "git",
            "remote",
            "add",
            "origin",
            "https://user:tok@host/r.git",
        ],
    );
    let result = scan(dir.path()).await;
    assert_eq!(
        result.repos[0].remote.as_deref(),
        Some("https://host/r.git")
    );
}

#[cfg(windows)]
#[tokio::test]
async fn scan_root_is_not_verbatim() {
    let dir = tempfile::tempdir().unwrap();
    let result = scan(dir.path()).await;
    let canonical = fs::canonicalize(dir.path()).unwrap();
    assert_eq!(
        result.root,
        kas_domain::plain_path(&canonical),
        "scan root should be the plain form of the canonical path"
    );
    assert!(
        !result.root.to_string_lossy().starts_with(r"\\?\"),
        "scan root still verbatim: {}",
        result.root.display()
    );
}

#[tokio::test]
async fn folder_scanner_suite() {
    kas_app::testing::suites::folder_scanner::run(&scanner()).await;
}

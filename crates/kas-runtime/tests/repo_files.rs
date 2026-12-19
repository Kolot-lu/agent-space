//! Integration tests for [`GitRepoFiles`] on temporary git repositories.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::AppError;
use kas_app::ports::RepoFiles;
use kas_runtime::GitRepoFiles;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;

fn git(cwd: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn init_repo(path: &Path) {
    fs::create_dir_all(path).expect("mkdir");
    git(path, &["init", "-b", "main"]);
    git(path, &["config", "user.email", "test@example.com"]);
    git(path, &["config", "user.name", "Test"]);
}

fn commit_file(repo: &Path, rel: &str, body: &[u8]) {
    let full = repo.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).expect("mkdir");
    }
    fs::write(&full, body).expect("write");
    git(repo, &["add", rel]);
}

#[tokio::test]
async fn tracked_lists_blob_ids() {
    let dir = tempdir().expect("tempdir");
    init_repo(dir.path());
    commit_file(dir.path(), "README.md", b"hello\n");
    commit_file(dir.path(), "src/lib.rs", b"fn x() {}\n");
    git(dir.path(), &["commit", "-m", "init"]);

    let files = GitRepoFiles::new()
        .tracked(dir.path())
        .await
        .expect("tracked");
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].0, "README.md");
    assert_eq!(files[1].0, "src/lib.rs");
    for (path, blob) in &files {
        let hashed = git(dir.path(), &["hash-object", path]);
        assert_eq!(blob.as_str(), hashed);
    }
}

#[tokio::test]
async fn read_rejects_escape_and_skips_binary() {
    let dir = tempdir().expect("tempdir");
    init_repo(dir.path());
    commit_file(dir.path(), "ok.txt", b"plain\n");
    commit_file(dir.path(), "bin.dat", b"a\0b");
    git(dir.path(), &["commit", "-m", "init"]);
    let files = GitRepoFiles::new();

    let err = files
        .read(dir.path(), "../secret", 1024)
        .await
        .expect_err("parent");
    assert!(matches!(err, AppError::Validation(_)));

    let abs = dir.path().join("ok.txt");
    let err = files
        .read(dir.path(), abs.to_str().expect("utf8"), 1024)
        .await
        .expect_err("absolute");
    assert!(matches!(err, AppError::Validation(_)));

    let text = files
        .read(dir.path(), "ok.txt", 1024)
        .await
        .expect("read")
        .expect("text");
    assert_eq!(text, "plain\n");

    let binary = files.read(dir.path(), "bin.dat", 1024).await.expect("read");
    assert!(binary.is_none());
}

#[tokio::test]
async fn tree_hash_matches_head_and_empty_repo_is_none() {
    let born = tempdir().expect("tempdir");
    init_repo(born.path());
    commit_file(born.path(), "README.md", b"hello\n");
    git(born.path(), &["commit", "-m", "init"]);
    let expected = git(born.path(), &["rev-parse", "HEAD^{tree}"]);
    let hash = GitRepoFiles::new()
        .tree_hash(born.path(), "")
        .await
        .expect("tree_hash")
        .expect("hash");
    assert_eq!(hash, expected);

    let empty = tempdir().expect("tempdir");
    init_repo(empty.path());
    let missing = GitRepoFiles::new()
        .tree_hash(empty.path(), "")
        .await
        .expect("tree_hash");
    assert!(missing.is_none());
}

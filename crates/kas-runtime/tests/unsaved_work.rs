//! What a checkout holds that its default branch does not.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{UnsavedWork, Workspace};
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{init_git_repo, write_file};
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::{TempDir, tempdir};

fn git(cwd: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git");
    assert!(
        done.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn commit(cwd: &Path, file: &str, subject: &str) {
    write_file(cwd, file, subject);
    git(cwd, &["add", file]);
    git(cwd, &["commit", "-q", "-m", subject]);
}

/// A repository on `main` with a checkout of the branch `work` beside it.
fn repo_with_checkout() -> (TempDir, PathBuf, PathBuf) {
    let dir = tempdir().expect("temp");
    let repo = dir.path().join("repo");
    std::fs::create_dir(&repo).expect("repo dir");
    init_git_repo(&repo);
    git(&repo, &["branch", "-M", "main"]);
    let checkout = dir.path().join("checkout");
    let path = checkout.to_str().expect("utf8");
    git(&repo, &["worktree", "add", "-q", "-b", "work", path]);
    (dir, repo, checkout)
}

async fn inspect(dir: &TempDir, checkout: &Path, base: Option<&str>) -> UnsavedWork {
    GitWorkspace::new(dir.path().join("zone"))
        .expect("workspace")
        .unsaved_work(checkout, base)
        .await
        .expect("inspect")
}

#[tokio::test]
async fn files_and_own_commits_are_listed() {
    let (dir, _repo, checkout) = repo_with_checkout();
    assert!(inspect(&dir, &checkout, Some("main")).await.is_empty());

    commit(&checkout, "a.txt", "add a");
    write_file(&checkout, "loose.txt", "not committed");
    let work = inspect(&dir, &checkout, Some("main")).await;
    assert_eq!(work.branch.as_deref(), Some("work"));
    assert_eq!((work.file_count, work.commit_count), (1, 1));
    assert_eq!(work.files, ["loose.txt"]);
    assert!(work.commits[0].ends_with(" add a"), "{:?}", work.commits);
}

#[tokio::test]
async fn cherry_picked_commit_is_not_unsaved() {
    let (dir, repo, checkout) = repo_with_checkout();
    commit(&checkout, "a.txt", "add a");
    // `main` moves first, so the pick gets another id.
    commit(&repo, "other.txt", "unrelated");
    git(&repo, &["cherry-pick", "work"]);
    assert!(inspect(&dir, &checkout, Some("main")).await.is_empty());

    commit(&checkout, "b.txt", "add b");
    let work = inspect(&dir, &checkout, Some("main")).await;
    assert_eq!(work.commit_count, 1);
}

#[tokio::test]
async fn unknown_default_branch_counts_every_commit() {
    let (dir, _repo, checkout) = repo_with_checkout();
    let work = inspect(&dir, &checkout, Some("no-such-branch")).await;
    assert!(work.commit_count >= 1, "{work:?}");
}

#[tokio::test]
async fn detached_checkout_counts_commits_no_branch_holds() {
    let (dir, _repo, checkout) = repo_with_checkout();
    git(&checkout, &["checkout", "-q", "--detach"]);
    assert!(inspect(&dir, &checkout, None).await.is_empty());
    commit(&checkout, "a.txt", "made while detached");
    let work = inspect(&dir, &checkout, None).await;
    assert_eq!(work.commit_count, 1);
    assert_eq!(work.branch, None);
}

#[tokio::test]
async fn a_merge_counts_only_when_it_added_something() {
    let (dir, repo, checkout) = repo_with_checkout();
    commit(&repo, "main-only.txt", "on main");
    git(
        &checkout,
        &["merge", "-q", "--no-ff", "--no-commit", "main"],
    );
    git(&checkout, &["commit", "-q", "-m", "merge main"]);
    assert!(inspect(&dir, &checkout, Some("main")).await.is_empty());

    commit(&repo, "more.txt", "more on main");
    git(
        &checkout,
        &["merge", "-q", "--no-ff", "--no-commit", "main"],
    );
    write_file(&checkout, "in-the-merge.txt", "only in this merge");
    git(&checkout, &["add", "in-the-merge.txt"]);
    git(&checkout, &["commit", "-q", "-m", "merge with a change"]);
    let work = inspect(&dir, &checkout, Some("main")).await;
    assert_eq!(work.commit_count, 1, "{work:?}");
}

#[tokio::test]
async fn missing_folder_holds_nothing_and_a_plain_one_is_an_error() {
    let dir = tempdir().expect("temp");
    let gone = dir.path().join("gone");
    assert!(inspect(&dir, &gone, Some("main")).await.is_empty());
    let plain = dir.path().join("plain");
    std::fs::create_dir(&plain).expect("plain");
    write_file(&plain, "a.txt", "x");
    let workspace = GitWorkspace::new(dir.path().join("zone")).expect("workspace");
    assert!(workspace.unsaved_work(&plain, Some("main")).await.is_err());
}

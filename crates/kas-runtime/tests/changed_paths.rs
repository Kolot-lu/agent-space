//! Real-git tests for [`Workspace::changed_paths`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::Workspace;
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{init_git_repo, run_in, write_file};
use std::path::PathBuf;
use tempfile::TempDir;

struct Fixture {
    _repo: TempDir,
    _base: TempDir,
    workspace: GitWorkspace,
    worktree: PathBuf,
}

async fn open() -> Fixture {
    let repo = tempfile::Builder::new()
        .prefix("kas-changed-repo-")
        .tempdir()
        .expect("changed-paths repo");
    init_git_repo(repo.path());
    let zone = tempfile::Builder::new()
        .prefix("kas-changed-zone-")
        .tempdir()
        .expect("changed-paths zone");
    let workspace = GitWorkspace::new(zone.path().join("legacy")).expect("changed-paths workspace");
    let agent = AgentName::new("paths-worker").expect("agent");
    let worktree = workspace
        .create_worktree(zone.path(), &agent, repo.path())
        .await
        .expect("changed-paths worktree");
    Fixture {
        _repo: repo,
        _base: zone,
        workspace,
        worktree,
    }
}

async fn paths(fx: &Fixture) -> Vec<String> {
    fx.workspace
        .changed_paths(&fx.worktree, "main")
        .await
        .expect("changed_paths")
}

#[tokio::test]
async fn committed_change_since_merge_base() {
    let fx = open().await;
    write_file(&fx.worktree, "committed.txt", "one\n");
    run_in(&fx.worktree, &["git", "add", "committed.txt"]);
    run_in(&fx.worktree, &["git", "commit", "-m", "committed"]);
    assert_eq!(paths(&fx).await, vec!["committed.txt".to_owned()]);
}

#[tokio::test]
async fn staged_change() {
    let fx = open().await;
    write_file(&fx.worktree, "staged.txt", "two\n");
    run_in(&fx.worktree, &["git", "add", "staged.txt"]);
    assert_eq!(paths(&fx).await, vec!["staged.txt".to_owned()]);
}

#[tokio::test]
async fn unstaged_change() {
    let fx = open().await;
    write_file(&fx.worktree, "README.md", "hello\nmore\n");
    assert_eq!(paths(&fx).await, vec!["README.md".to_owned()]);
}

#[tokio::test]
async fn untracked_file() {
    let fx = open().await;
    write_file(&fx.worktree, "loose.txt", "three\n");
    assert_eq!(paths(&fx).await, vec!["loose.txt".to_owned()]);
}

#[tokio::test]
async fn ignored_file_is_omitted() {
    let fx = open().await;
    write_file(&fx.worktree, ".gitignore", "secret.txt\n");
    run_in(&fx.worktree, &["git", "add", ".gitignore"]);
    run_in(&fx.worktree, &["git", "commit", "-m", "ignore"]);
    write_file(&fx.worktree, "secret.txt", "nope\n");
    write_file(&fx.worktree, "visible.txt", "yes\n");
    assert_eq!(
        paths(&fx).await,
        vec![".gitignore".to_owned(), "visible.txt".to_owned()]
    );
}

#[tokio::test]
async fn work_on_top_of_a_commit_is_listed_against_that_commit_only() {
    let fx = open().await;
    write_file(&fx.worktree, "batch.txt", "from the batch\n");
    run_in(&fx.worktree, &["git", "add", "batch.txt"]);
    run_in(&fx.worktree, &["git", "commit", "-m", "batch"]);
    let batch = fx
        .workspace
        .head_commit(&fx.worktree)
        .await
        .expect("head_commit")
        .expect("a commit");
    write_file(&fx.worktree, "own.txt", "mine\n");
    run_in(&fx.worktree, &["git", "add", "own.txt"]);
    run_in(&fx.worktree, &["git", "commit", "-m", "own"]);

    assert_eq!(
        paths(&fx).await,
        vec!["batch.txt".to_owned(), "own.txt".to_owned()]
    );
    let beyond = fx
        .workspace
        .changed_paths(&fx.worktree, &batch)
        .await
        .expect("changed_paths");
    assert_eq!(beyond, vec!["own.txt".to_owned()]);
    assert_ne!(
        fx.workspace.head_commit(&fx.worktree).await.expect("head"),
        Some(batch)
    );
}

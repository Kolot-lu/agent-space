//! `Workspace::push_branch` against a local bare remote.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::{
    fs,
    path::{Path, PathBuf},
};

use kas_app::{AppError, PushAuth, PushOutcome, Workspace};
use kas_domain::SecretValue;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo};
use tempfile::{TempDir, tempdir};

struct PushFx {
    _repo: TempDir,
    _zone: TempDir,
    _legacy: TempDir,
    remote: TempDir,
    ws: GitWorkspace,
    repo_path: PathBuf,
    tree: PathBuf,
    branch: String,
}

fn auth() -> PushAuth {
    PushAuth {
        username: "x-access-token".into(),
        token: SecretValue::new("seed-token-value").expect("token"),
    }
}

fn open() -> PushFx {
    let repo = tempdir().expect("repo");
    init_git_repo(repo.path());
    let remote = tempdir().expect("remote");
    let _ = git_out(remote.path(), &["init", "--bare", "-b", "main"]);
    let zone = tempdir().expect("zone");
    let tree = zone.path().join("checkout");
    let branch = "kas/test/worker".to_owned();
    let tree_arg = tree.to_string_lossy().into_owned();
    let _ = git_out(repo.path(), &["worktree", "add", "-b", &branch, &tree_arg]);
    let legacy = tempdir().expect("legacy");
    PushFx {
        repo_path: repo.path().to_path_buf(),
        _repo: repo,
        _zone: zone,
        ws: GitWorkspace::new(legacy.path().to_path_buf()).expect("ws"),
        _legacy: legacy,
        remote,
        tree,
        branch,
    }
}

fn commit(dir: &Path, name: &str) {
    fs::write(dir.join(name), name).expect("write");
    let _ = git_out(dir, &["add", name]);
    let _ = git_out(dir, &["commit", "-m", name]);
}

async fn push(fx: &PushFx) -> Result<PushOutcome, AppError> {
    let remote = fx.remote.path().to_string_lossy().into_owned();
    fx.ws
        .push_branch(&fx.repo_path, &fx.tree, &fx.branch, &remote, Some(&auth()))
        .await
}

#[tokio::test]
async fn pushes_branch_to_local_bare_remote() {
    let fx = open();
    commit(&fx.tree, "a.txt");
    let outcome = push(&fx).await.expect("push");
    let head = git_out(&fx.tree, &["rev-parse", "HEAD"]);
    assert_eq!(outcome, PushOutcome::Pushed { sha: head.clone() });
    let remote_head = git_out(
        fx.remote.path(),
        &["rev-parse", &format!("refs/heads/{}", fx.branch)],
    );
    assert_eq!(remote_head, head);
}

#[tokio::test]
async fn non_fast_forward_is_rejected_not_an_error() {
    let fx = open();
    commit(&fx.tree, "a.txt");
    push(&fx).await.expect("first push");
    let other = tempdir().expect("other");
    let url = fx.remote.path().to_string_lossy().into_owned();
    let _ = git_out(other.path(), &["clone", &url, "."]);
    let _ = git_out(other.path(), &["config", "user.email", "o@example.com"]);
    let _ = git_out(other.path(), &["config", "user.name", "Other"]);
    let _ = git_out(other.path(), &["checkout", &fx.branch]);
    commit(other.path(), "theirs.txt");
    let _ = git_out(other.path(), &["push", "origin", &fx.branch]);
    commit(&fx.tree, "mine.txt");
    let outcome = push(&fx).await.expect("push");
    let PushOutcome::Rejected { reason } = outcome else {
        panic!("expected rejection, got {outcome:?}");
    };
    assert!(
        reason.contains("rejected") || reason.contains("non-fast-forward"),
        "{reason}"
    );
    assert!(!reason.contains("seed-token-value"));
}

#[tokio::test]
async fn invalid_branch_and_credentialed_remote_are_validation_errors() {
    let fx = open();
    let bad = fx
        .ws
        .push_branch(&fx.repo_path, &fx.tree, "-x", "/tmp/none", None)
        .await
        .expect_err("branch");
    assert!(matches!(bad, AppError::Validation(_)));
    let creds = fx
        .ws
        .push_branch(
            &fx.repo_path,
            &fx.tree,
            &fx.branch,
            "https://tok@github.com/a/b.git",
            None,
        )
        .await
        .expect_err("remote");
    assert!(matches!(creds, AppError::Validation(_)));
}

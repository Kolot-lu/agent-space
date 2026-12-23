//! Integration tests for detached read-only snapshots ([`kas_app::Workspace::create_snapshot`]).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::{Workspace, WorktreeRemoval};
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo, run_in, write_file};
use std::path::Path;
use tempfile::{TempDir, tempdir};

struct Fixture {
    repo: TempDir,
    zone: TempDir,
    workspace: GitWorkspace,
    agent: AgentName,
}

fn fixture() -> Fixture {
    let repo = tempdir().expect("repo");
    init_git_repo(repo.path());
    let zone = tempdir().expect("zone");
    let workspace = GitWorkspace::new(zone.path().to_path_buf()).expect("workspace");
    Fixture {
        repo,
        zone,
        workspace,
        agent: AgentName::new("worker").expect("agent"),
    }
}

fn branch(repo: &Path) -> String {
    git_out(repo, &["symbolic-ref", "--short", "HEAD"])
}

fn commit_file(repo: &Path, name: &str) {
    write_file(repo, name, "x\n");
    run_in(repo, &["git", "add", "."]);
    run_in(repo, &["git", "commit", "-q", "-m", name]);
}

async fn snapshot(fx: &Fixture) -> kas_app::SnapshotCheckout {
    let branch = branch(fx.repo.path());
    fx.workspace
        .create_snapshot(fx.zone.path(), &fx.agent, fx.repo.path(), &branch)
        .await
        .expect("snapshot")
}

#[tokio::test]
async fn snapshot_is_detached_at_head_and_named_ro() {
    let fx = fixture();
    let snap = snapshot(&fx).await;
    let repo_dir = fx.repo.path().file_name().expect("name").to_string_lossy();
    assert_eq!(
        snap.path,
        fx.zone
            .path()
            .join("worktrees")
            .join("worker")
            .join(format!("{repo_dir}.ro"))
    );
    assert!(!snap.kept_dirty);
    assert_eq!(
        git_out(&snap.path, &["rev-parse", "HEAD"]),
        git_out(fx.repo.path(), &["rev-parse", "HEAD"])
    );
    let head = git_out(&snap.path, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(head, "HEAD", "snapshot must be detached");
}

#[tokio::test]
async fn clean_snapshot_moves_to_new_head_and_dirty_one_is_kept() {
    let fx = fixture();
    let snap = snapshot(&fx).await;
    commit_file(fx.repo.path(), "later.txt");
    let refreshed = snapshot(&fx).await;
    assert_eq!(refreshed.path, snap.path);
    assert!(!refreshed.kept_dirty);
    assert!(snap.path.join("later.txt").exists());

    write_file(&snap.path, "scratch.txt", "mine\n");
    commit_file(fx.repo.path(), "newest.txt");
    let kept = snapshot(&fx).await;
    assert!(kept.kept_dirty);
    assert!(!snap.path.join("newest.txt").exists());
    assert!(snap.path.join("scratch.txt").exists());
}

#[tokio::test]
async fn snapshot_is_removed_when_clean_and_kept_when_dirty() {
    let fx = fixture();
    let snap = snapshot(&fx).await;
    write_file(&snap.path, "scratch.txt", "mine\n");
    let kept = fx
        .workspace
        .remove_worktree(fx.zone.path(), &snap.path)
        .await
        .expect("remove");
    assert_eq!(kept, WorktreeRemoval::KeptWithChanges);
    std::fs::remove_file(snap.path.join("scratch.txt")).expect("rm");
    let removed = fx
        .workspace
        .remove_worktree(fx.zone.path(), &snap.path)
        .await
        .expect("remove");
    assert_eq!(removed, WorktreeRemoval::Removed);
    assert!(!snap.path.exists());
}

#[tokio::test]
async fn unknown_default_branch_is_a_validation_error() {
    let fx = fixture();
    let err = fx
        .workspace
        .create_snapshot(fx.zone.path(), &fx.agent, fx.repo.path(), "nope")
        .await
        .unwrap_err();
    assert!(matches!(err, kas_app::AppError::Validation(_)));
}

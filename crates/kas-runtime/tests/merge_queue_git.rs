//! Integration tests for merge-queue git mechanics on [`Workspace`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use kas_app::{AdvanceOutcome, AppError, CandidateOutcome, SyncOutcome, Workspace};
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo};
use tempfile::{TempDir, tempdir};

struct QueueFx {
    repo: TempDir,
    zone: TempDir,
    _legacy: TempDir,
    ws: GitWorkspace,
    tree: PathBuf,
}

async fn open_queue() -> QueueFx {
    let repo = tempdir().expect("repo");
    init_git_repo(repo.path());
    let zone = tempdir().expect("zone");
    let legacy = tempdir().expect("legacy");
    let ws = GitWorkspace::new(legacy.path().to_path_buf()).expect("ws");
    let tree = ws
        .create_worktree(
            zone.path(),
            &AgentName::new("worker").expect("agent"),
            repo.path(),
        )
        .await
        .expect("tree");
    QueueFx {
        repo,
        zone,
        _legacy: legacy,
        ws,
        tree,
    }
}

fn commit_file(dir: &Path, rel: &str, body: &str, message: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("mkdir");
    }
    fs::write(&path, body).expect("write");
    let _ = git_out(dir, &["add", rel]);
    let _ = git_out(dir, &["commit", "-m", message]);
}

fn write_rel(dir: &Path, rel: &str, body: &str) {
    fs::write(dir.join(rel), body).expect("write");
}

const MSG: &str = "Title\n\nMerged from agent.";
const NAME: &str = "demo";

async fn candidate(fx: &QueueFx) -> CandidateOutcome {
    fx.ws
        .merge_candidate(fx.repo.path(), &fx.tree, "main", MSG)
        .await
        .expect("candidate")
}

async fn advance(fx: &QueueFx, expected: &str, commit: &str) -> AdvanceOutcome {
    fx.ws
        .advance_target(fx.repo.path(), "main", expected, commit)
        .await
        .expect("advance")
}

async fn ready_ok(fx: &QueueFx) -> (String, String) {
    commit_file(&fx.tree, "ok.txt", "ok\n", "ok");
    match candidate(fx).await {
        CandidateOutcome::Ready {
            commit,
            target_head,
        } => (commit, target_head),
        other => panic!("expected Ready, got {other:?}"),
    }
}

fn tip(repo: &Path, rev: &str) -> String {
    git_out(repo, &["rev-parse", rev])
}

#[tokio::test]
async fn candidate_after_target_moved_leaves_refs() {
    let fx = open_queue().await;
    commit_file(&fx.tree, "feat.txt", "feat\n", "feat");
    commit_file(fx.repo.path(), "main.txt", "main\n", "main move");
    let target = tip(fx.repo.path(), "main");
    let branch = tip(&fx.tree, "HEAD");
    let CandidateOutcome::Ready {
        commit,
        target_head,
    } = candidate(&fx).await
    else {
        panic!("expected Ready");
    };
    assert_eq!(target_head, target);
    let parents: Vec<_> = git_out(
        fx.repo.path(),
        &["rev-list", "--parents", "-n", "1", &commit],
    )
    .split_whitespace()
    .skip(1)
    .map(ToOwned::to_owned)
    .collect();
    assert_eq!(parents, vec![target.clone(), branch.clone()]);
    assert_eq!(tip(fx.repo.path(), "main"), target_head);
    assert_eq!(tip(&fx.tree, "HEAD"), branch);
}

#[tokio::test]
async fn candidate_nothing_to_merge() {
    let fx = open_queue().await;
    assert_eq!(candidate(&fx).await, CandidateOutcome::NothingToMerge);
}

#[tokio::test]
async fn candidate_conflicts_leave_refs() {
    let fx = open_queue().await;
    commit_file(&fx.tree, "clash.txt", "agent\n", "agent");
    commit_file(fx.repo.path(), "clash.txt", "main\n", "main");
    let target = tip(fx.repo.path(), "main");
    let branch = tip(&fx.tree, "HEAD");
    match candidate(&fx).await {
        CandidateOutcome::Conflicts { files } => {
            assert!(files.iter().any(|path| path == "clash.txt"), "{files:?}");
        }
        other => panic!("expected Conflicts, got {other:?}"),
    }
    assert_eq!(tip(fx.repo.path(), "main"), target);
    assert_eq!(tip(&fx.tree, "HEAD"), branch);
}

#[tokio::test]
async fn candidate_commits_dirty_agent_worktree_first() {
    let fx = open_queue().await;
    write_rel(&fx.tree, "new.txt", "new\n");
    let CandidateOutcome::Ready { commit, .. } = candidate(&fx).await else {
        panic!("expected Ready");
    };
    assert_eq!(git_out(&fx.tree, &["status", "--porcelain"]), "");
    let names = git_out(fx.repo.path(), &["ls-tree", "-r", "--name-only", &commit]);
    assert!(names.lines().any(|path| path == "new.txt"));
}

#[tokio::test]
async fn scratch_created_reused_keeps_ignored_drops_untracked() {
    let fx = open_queue().await;
    commit_file(&fx.tree, ".gitignore", "target/\n", "ignore");
    commit_file(&fx.tree, "feat.txt", "feat\n", "feat");
    let CandidateOutcome::Ready { commit, .. } = candidate(&fx).await else {
        panic!("expected Ready");
    };
    let scratch = fx.zone.path().join("merge").join(NAME);
    let first = fx
        .ws
        .checkout_scratch(fx.zone.path(), fx.repo.path(), NAME, &commit)
        .await
        .expect("create");
    assert_eq!(first, scratch);
    fs::create_dir_all(first.join("target")).expect("cache dir");
    fs::write(first.join("target").join("x"), "cache\n").expect("ignored");
    write_rel(&first, "junk.txt", "junk\n");
    let second = fx
        .ws
        .checkout_scratch(fx.zone.path(), fx.repo.path(), NAME, &commit)
        .await
        .expect("reuse");
    assert_eq!(second, first);
    assert!(second.join("target").join("x").exists());
    assert!(!second.join("junk.txt").exists());
}

#[tokio::test]
async fn scratch_refuses_foreign_directory() {
    let fx = open_queue().await;
    let foreign = fx.zone.path().join("merge").join(NAME);
    fs::create_dir_all(&foreign).expect("foreign");
    write_rel(&foreign, "keep.txt", "keep\n");
    let err = fx
        .ws
        .checkout_scratch(
            fx.zone.path(),
            fx.repo.path(),
            NAME,
            &tip(fx.repo.path(), "main"),
        )
        .await
        .expect_err("foreign");
    assert!(matches!(
        err,
        AppError::Validation(msg) if msg == "scratch path is not a checkout of this repo"
    ));
    assert_eq!(
        fs::read_to_string(foreign.join("keep.txt")).unwrap(),
        "keep\n"
    );
}

#[tokio::test]
async fn scratch_recreates_after_folder_deleted() {
    let fx = open_queue().await;
    let (first_commit, _) = ready_ok(&fx).await;
    let scratch = fx
        .ws
        .checkout_scratch(fx.zone.path(), fx.repo.path(), NAME, &first_commit)
        .await
        .expect("create");
    fs::remove_dir_all(&scratch).expect("delete scratch");
    commit_file(&fx.tree, "next.txt", "next\n", "next");
    let CandidateOutcome::Ready { commit, .. } = candidate(&fx).await else {
        panic!("expected Ready");
    };
    let again = fx
        .ws
        .checkout_scratch(fx.zone.path(), fx.repo.path(), NAME, &commit)
        .await
        .expect("recreate");
    assert_eq!(again, scratch);
    assert_eq!(tip(&again, "HEAD"), commit);
}

#[tokio::test]
async fn advance_checked_out_clean() {
    let fx = open_queue().await;
    let (commit, expected) = ready_ok(&fx).await;
    assert_eq!(
        advance(&fx, &expected, &commit).await,
        AdvanceOutcome::Advanced
    );
    assert_eq!(tip(fx.repo.path(), "main"), commit);
    assert!(fx.repo.path().join("ok.txt").exists());
}

#[tokio::test]
async fn advance_checked_out_dirty() {
    let fx = open_queue().await;
    let (commit, expected) = ready_ok(&fx).await;
    write_rel(fx.repo.path(), "user.txt", "local\n");
    match advance(&fx, &expected, &commit).await {
        AdvanceOutcome::TargetDirty { files } => {
            assert!(files.iter().any(|path| path.contains("user.txt")));
        }
        other => panic!("expected TargetDirty, got {other:?}"),
    }
    assert_eq!(tip(fx.repo.path(), "main"), expected);
}

#[tokio::test]
async fn advance_checked_out_moved() {
    let fx = open_queue().await;
    let (commit, expected) = ready_ok(&fx).await;
    commit_file(fx.repo.path(), "later.txt", "later\n", "moved");
    assert_eq!(
        advance(&fx, &expected, &commit).await,
        AdvanceOutcome::TargetMoved
    );
    assert_ne!(tip(fx.repo.path(), "main"), commit);
}

#[tokio::test]
async fn advance_not_checked_out_cas_hit_and_miss() {
    let fx = open_queue().await;
    let (commit, expected) = ready_ok(&fx).await;
    let _ = git_out(fx.repo.path(), &["checkout", "-b", "other"]);
    assert_eq!(
        advance(&fx, &expected, &commit).await,
        AdvanceOutcome::Advanced
    );
    assert_eq!(tip(fx.repo.path(), "main"), commit);

    commit_file(&fx.tree, "more.txt", "more\n", "more");
    let CandidateOutcome::Ready {
        commit: next,
        target_head: now,
    } = candidate(&fx).await
    else {
        panic!("expected Ready");
    };
    let _ = git_out(
        fx.repo.path(),
        &["update-ref", "refs/heads/main", &expected],
    );
    assert_eq!(advance(&fx, &now, &next).await, AdvanceOutcome::TargetMoved);
    assert_eq!(tip(fx.repo.path(), "main"), expected);
}

#[tokio::test]
async fn after_advance_sync_fast_forwards_agent_worktree() {
    let fx = open_queue().await;
    let (commit, expected) = ready_ok(&fx).await;
    assert_eq!(
        advance(&fx, &expected, &commit).await,
        AdvanceOutcome::Advanced
    );
    let branch = git_out(&fx.tree, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert!(
        Command::new("git")
            .args(["merge-base", "--is-ancestor", &branch, "main"])
            .current_dir(fx.repo.path())
            .status()
            .expect("ancestor")
            .success()
    );
    let sync = fx.ws.sync_worktree(&fx.tree, "main").await.expect("sync");
    assert!(matches!(sync, SyncOutcome::FastForwarded { .. }));
    assert_eq!(tip(&fx.tree, "HEAD"), commit);
}

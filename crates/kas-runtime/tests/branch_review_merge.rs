//! Integration tests for [`Workspace::branch_review`] and [`Workspace::merge_branch`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::{MergeOutcome, Workspace};
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo, run_in, write_file};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::{TempDir, tempdir};

struct Fixture {
    repo_dir: TempDir,
    _base: TempDir,
    workspace: GitWorkspace,
    worktree: PathBuf,
}

async fn open_with_worktree() -> Fixture {
    let repo_dir = tempdir().expect("repo");
    init_git_repo(repo_dir.path());
    let base = tempdir().expect("base");
    let workspace = GitWorkspace::new(base.path().to_path_buf()).expect("workspace");
    let agent = AgentName::new("worker").expect("agent");
    let worktree = workspace
        .create_worktree(base.path(), &agent, repo_dir.path())
        .await
        .expect("worktree");
    Fixture {
        repo_dir,
        _base: base,
        workspace,
        worktree,
    }
}

fn main_tip(repo: &Path) -> String {
    git_out(repo, &["rev-parse", "main"])
}

fn plant_conflict(fx: &Fixture) {
    commit_file(&fx.worktree, "clash.txt", "agent\n", "agent");
    commit_file(fx.repo_dir.path(), "clash.txt", "main\n", "main");
}

fn commit_file(dir: &Path, rel: &str, body: &str, message: &str) {
    write_file(dir, rel, body);
    run_in(dir, &["git", "add", rel]);
    run_in(dir, &["git", "commit", "-m", message]);
}

const MERGE_MSG: &str = "Title\n\nMerged from agent.";

async fn merge(fx: &Fixture) -> MergeOutcome {
    fx.workspace
        .merge_branch(fx.repo_dir.path(), &fx.worktree, "main", MERGE_MSG)
        .await
        .expect("merge")
}

#[tokio::test]
async fn review_sees_committed_and_uncommitted() {
    let fx = open_with_worktree().await;
    write_file(&fx.worktree, "feat.txt", "one\n");
    run_in(&fx.worktree, &["git", "add", "feat.txt"]);
    run_in(&fx.worktree, &["git", "commit", "-m", "feat"]);
    write_file(&fx.worktree, "dirty.txt", "two\n");
    write_file(&fx.worktree, "feat.txt", "one\nmore\n");

    let review = fx
        .workspace
        .branch_review(fx.repo_dir.path(), &fx.worktree, "main")
        .await
        .expect("review");
    assert!(review.branch.contains("worker"));
    assert_eq!(review.target, "main");
    assert_eq!(review.commits_ahead, 1);
    assert!(review.uncommitted_files >= 1);
    assert_eq!(review.conflicts, Vec::<String>::new());
    let paths: Vec<_> = review.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"feat.txt"));
    assert!(paths.contains(&"dirty.txt"));
}

#[tokio::test]
async fn review_counts_untracked_lines_and_expands_new_folders() {
    let fx = open_with_worktree().await;
    write_file(&fx.worktree, "notes.txt", "one\ntwo\nthree\n");
    write_file(&fx.worktree, "nested/inside.txt", "alpha\nbeta\n");
    fs::write(fx.worktree.join("blob.bin"), [0_u8, 1, 2, 3]).expect("binary");

    let review = fx
        .workspace
        .branch_review(fx.repo_dir.path(), &fx.worktree, "main")
        .await
        .expect("review");
    let notes = review
        .files
        .iter()
        .find(|file| file.path == "notes.txt")
        .expect("notes");
    assert_eq!((notes.added, notes.removed, notes.binary), (3, 0, false));
    let nested = review
        .files
        .iter()
        .find(|file| file.path == "nested/inside.txt")
        .expect("nested file");
    assert_eq!((nested.added, nested.removed, nested.binary), (2, 0, false));
    assert!(
        review.files.iter().all(|file| file.path != "nested"),
        "untracked folders must be expanded: {:?}",
        review.files
    );
    let blob = review
        .files
        .iter()
        .find(|file| file.path == "blob.bin")
        .expect("binary");
    assert!(blob.binary);
    assert_eq!((blob.added, blob.removed), (0, 0));
}

#[tokio::test]
async fn review_detects_conflicts() {
    let fx = open_with_worktree().await;
    plant_conflict(&fx);
    let review = fx
        .workspace
        .branch_review(fx.repo_dir.path(), &fx.worktree, "main")
        .await
        .expect("review");
    assert!(
        review.conflicts.iter().any(|p| p == "clash.txt"),
        "{:?}",
        review.conflicts
    );
}

#[tokio::test]
async fn merge_when_target_checked_out_and_clean() {
    let fx = open_with_worktree().await;
    commit_file(&fx.worktree, "ok.txt", "ok\n", "ok");
    let before = main_tip(fx.repo_dir.path());
    let MergeOutcome::Merged { commit } = merge(&fx).await else {
        panic!("expected Merged");
    };
    assert_ne!(commit, before);
    assert_eq!(main_tip(fx.repo_dir.path()), commit);
    assert!(fx.repo_dir.path().join("ok.txt").exists());
}

#[tokio::test]
async fn target_dirty_leaves_repo_untouched() {
    let fx = open_with_worktree().await;
    commit_file(&fx.worktree, "ok.txt", "ok\n", "ok");
    write_file(fx.repo_dir.path(), "user.txt", "local\n");
    let before = main_tip(fx.repo_dir.path());
    let MergeOutcome::TargetDirty { files } = merge(&fx).await else {
        panic!("expected TargetDirty");
    };
    assert!(files.iter().any(|f| f.contains("user.txt")));
    assert_eq!(main_tip(fx.repo_dir.path()), before);
    assert!(!fx.repo_dir.path().join("ok.txt").exists());
}

#[tokio::test]
async fn merge_when_target_not_checked_out() {
    let fx = open_with_worktree().await;
    commit_file(&fx.worktree, "side.txt", "side\n", "side");
    run_in(fx.repo_dir.path(), &["git", "checkout", "-b", "other"]);
    write_file(fx.repo_dir.path(), "keep.txt", "keep\n");
    let user_file = fs::read_to_string(fx.repo_dir.path().join("keep.txt")).unwrap();
    let before_main = main_tip(fx.repo_dir.path());
    let MergeOutcome::Merged { commit } = merge(&fx).await else {
        panic!("expected Merged");
    };
    assert_eq!(main_tip(fx.repo_dir.path()), commit);
    assert_ne!(commit, before_main);
    assert_eq!(
        fs::read_to_string(fx.repo_dir.path().join("keep.txt")).unwrap(),
        user_file
    );
    assert_eq!(
        git_out(fx.repo_dir.path(), &["rev-parse", "--abbrev-ref", "HEAD"]),
        "other"
    );
}

#[tokio::test]
async fn nothing_to_merge_when_equal() {
    let fx = open_with_worktree().await;
    let outcome = merge(&fx).await;
    assert_eq!(outcome, MergeOutcome::NothingToMerge);
}

#[tokio::test]
async fn dirty_worktree_is_committed_before_merge() {
    let fx = open_with_worktree().await;
    write_file(&fx.worktree, "new.txt", "new\n");
    let outcome = merge(&fx).await;
    assert!(matches!(outcome, MergeOutcome::Merged { .. }));
    assert!(fx.repo_dir.path().join("new.txt").exists());
    let status = git_out(&fx.worktree, &["status", "--porcelain"]);
    assert!(
        status.trim().is_empty(),
        "worktree should be clean: {status}"
    );
}

#[tokio::test]
async fn conflict_refusal_leaves_refs_unchanged() {
    let fx = open_with_worktree().await;
    plant_conflict(&fx);
    let before = main_tip(fx.repo_dir.path());
    assert!(matches!(merge(&fx).await, MergeOutcome::Conflicts { .. }));
    assert_eq!(main_tip(fx.repo_dir.path()), before);
}

#[tokio::test]
async fn target_dirty_reports_clean_dirty_and_unchecked() {
    let fx = open_with_worktree().await;
    let repo = fx.repo_dir.path();
    assert_eq!(
        fx.workspace
            .target_dirty(repo, "main")
            .await
            .expect("clean"),
        Vec::<String>::new()
    );
    write_file(repo, "local.txt", "dirty\n");
    let dirty = fx
        .workspace
        .target_dirty(repo, "main")
        .await
        .expect("dirty");
    assert!(dirty.iter().any(|path| path.contains("local.txt")));
    let other = fx
        .workspace
        .target_dirty(repo, "does-not-exist-branch")
        .await
        .expect("unchecked");
    assert_eq!(other, Vec::<String>::new());
}

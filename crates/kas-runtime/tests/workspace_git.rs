//! Integration tests for [`kas_runtime::GitWorkspace`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::{AppError, SyncOutcome, Workspace};
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo, init_unborn_git_repo, run_in, write_file};
use std::process::Command;
use tempfile::{TempDir, tempdir};

struct GitFixture {
    repo_dir: TempDir,
    base: TempDir,
    workspace: GitWorkspace,
}

fn open_git_workspace() -> GitFixture {
    let repo_dir = tempdir().expect("repo tempdir");
    init_git_repo(repo_dir.path());
    let base = tempdir().expect("worktree base");
    let workspace = GitWorkspace::new(base.path().to_path_buf()).expect("GitWorkspace::new");
    GitFixture {
        repo_dir,
        base,
        workspace,
    }
}

async fn checkout(fx: &GitFixture, agent: &AgentName) -> std::path::PathBuf {
    fx.workspace
        .create_worktree(fx.base.path(), agent, fx.repo_dir.path())
        .await
        .expect("create_worktree")
}

async fn drop_checkout(fx: &GitFixture, worktree: &std::path::Path) -> kas_app::WorktreeRemoval {
    fx.workspace
        .remove_worktree(fx.base.path(), worktree)
        .await
        .expect("remove_worktree")
}

#[tokio::test]
async fn workspace_add_remove() {
    let fx = open_git_workspace();
    let agent = AgentName::new("worker").expect("agent name");
    let worktree = checkout(&fx, &agent).await;
    assert!(worktree.exists(), "missing {}", worktree.display());
    assert_eq!(
        worktree,
        fx.base
            .path()
            .join("worktrees")
            .join(agent.as_str())
            .join(fx.repo_dir.path().file_name().expect("repo name"))
    );
    assert_eq!(
        git_out(&worktree, &["rev-parse", "--is-inside-work-tree"]),
        "true"
    );
    let branch = git_out(&worktree, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert!(
        branch.starts_with("kas/") && branch.ends_with("/worker"),
        "branch {branch}"
    );
    assert_eq!(
        drop_checkout(&fx, &worktree).await,
        kas_app::WorktreeRemoval::Removed
    );
    assert!(!worktree.exists(), "still present {}", worktree.display());
    let kept = git_out(
        fx.repo_dir.path(),
        &["rev-parse", "--verify", &format!("refs/heads/{branch}")],
    );
    assert_ne!(kept, "", "branch must remain after worktree remove");
}

#[tokio::test]
async fn two_projects_get_distinct_worktree_branches() {
    let fx = open_git_workspace();
    let agent = AgentName::new("worker").expect("agent name");
    let zone_a = tempdir().expect("zone a");
    let zone_b = tempdir().expect("zone b");
    let repo = fx.repo_dir.path();
    let wt_a = fx
        .workspace
        .create_worktree(zone_a.path(), &agent, repo)
        .await
        .expect("a");
    let wt_b = fx
        .workspace
        .create_worktree(zone_b.path(), &agent, repo)
        .await
        .expect("b");
    let branch_a = git_out(&wt_a, &["rev-parse", "--abbrev-ref", "HEAD"]);
    let branch_b = git_out(&wt_b, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_ne!(branch_a, branch_b);
    assert!(branch_a.starts_with("kas/") && branch_a.ends_with("/worker"));
    assert!(branch_b.starts_with("kas/"));
}

#[tokio::test]
async fn create_first_commit_on_unborn_then_refuses_second() {
    let repo_dir = tempdir().expect("repo tempdir");
    init_unborn_git_repo(repo_dir.path());
    std::fs::write(repo_dir.path().join("README.md"), "hello\n").expect("write");
    let base = tempdir().expect("worktree base");
    let workspace = GitWorkspace::new(base.path().to_path_buf()).expect("GitWorkspace::new");
    workspace
        .create_first_commit(repo_dir.path())
        .await
        .expect("first commit");
    assert_ne!(
        git_out(repo_dir.path(), &["rev-parse", "--verify", "HEAD"]),
        ""
    );
    assert!(git_out(repo_dir.path(), &["ls-files"]).contains("README.md"));
    let err = workspace
        .create_first_commit(repo_dir.path())
        .await
        .expect_err("second");
    assert!(matches!(err, AppError::Validation(msg) if msg.contains("already has commits")));
}

#[tokio::test]
async fn remove_keeps_dirty_worktree_and_leaves_main_repo() {
    let fx = open_git_workspace();
    let marker = fx.repo_dir.path().join("KEEP_ME.txt");
    std::fs::write(&marker, "main\n").expect("main file");

    let agent = AgentName::new("worker").expect("agent name");
    let worktree = checkout(&fx, &agent).await;
    let dirty = worktree.join("dirty.txt");
    std::fs::write(&dirty, "local change\n").expect("dirty file");
    let porcelain = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=normal"])
        .current_dir(&worktree)
        .env("LANG", "de_DE.UTF-8")
        .env("LC_ALL", "de_DE.UTF-8")
        .output()
        .expect("git status");
    assert!(porcelain.status.success());
    assert_ne!(String::from_utf8_lossy(&porcelain.stdout).trim(), "");

    assert_eq!(
        drop_checkout(&fx, &worktree).await,
        kas_app::WorktreeRemoval::KeptWithChanges
    );
    assert!(worktree.exists(), "dirty worktree must stay");
    assert_eq!(
        std::fs::read_to_string(&dirty).expect("dirty"),
        "local change\n"
    );
    assert_eq!(std::fs::read_to_string(&marker).expect("main"), "main\n");
    assert!(fx.repo_dir.path().join(".git").exists());
}

#[tokio::test]
async fn remove_refuses_path_outside_worktrees_base() {
    let fx = open_git_workspace();
    let err = fx
        .workspace
        .remove_worktree(fx.base.path(), fx.repo_dir.path())
        .await
        .expect_err("outside");
    assert!(matches!(err, AppError::Validation(msg) if msg.contains("outside")));
}

#[tokio::test]
async fn remove_accepts_legacy_base_paths() {
    let fx = open_git_workspace();
    let agent = AgentName::new("legacy").expect("agent name");
    let worktree = checkout(&fx, &agent).await;
    let legacy = fx
        .base
        .path()
        .join("old-project")
        .join("legacy")
        .join(fx.repo_dir.path().file_name().expect("repo name"));
    std::fs::create_dir_all(legacy.parent().expect("parent")).expect("legacy parent");
    // Recreate the checkout under the legacy base so removal can be tested there.
    let _ = std::process::Command::new("git")
        .args([
            "worktree",
            "move",
            worktree.to_str().expect("utf8"),
            legacy.to_str().expect("utf8"),
        ])
        .current_dir(fx.repo_dir.path())
        .status()
        .expect("git worktree move");
    let zone = tempdir().expect("other zone");
    let outcome = fx
        .workspace
        .remove_worktree(zone.path(), &legacy)
        .await
        .expect("legacy remove");
    assert_eq!(outcome, kas_app::WorktreeRemoval::Removed);
}

async fn create_on(
    fx: &GitFixture,
    branch: &str,
    base: &str,
) -> kas_app::AppResult<std::path::PathBuf> {
    let agent = AgentName::new("worker").expect("agent name");
    fx.workspace
        .create_worktree_on(fx.base.path(), &agent, fx.repo_dir.path(), branch, base)
        .await
}

fn head_branch(path: &std::path::Path) -> String {
    git_out(path, &["rev-parse", "--abbrev-ref", "HEAD"])
}

async fn sync_main(fx: &GitFixture, path: &std::path::Path) -> SyncOutcome {
    fx.workspace
        .sync_worktree(path, "main")
        .await
        .expect("sync")
}

fn commit_file(cwd: &std::path::Path, name: &str, body: &str, message: &str) {
    write_file(cwd, name, body);
    run_in(cwd, &["git", "add", name]);
    run_in(cwd, &["git", "commit", "-m", message]);
}

#[tokio::test]
async fn create_on_new_existing_busy_and_invalid_branches() {
    let fx = open_git_workspace();
    let topic = create_on(&fx, "topic", "main").await.expect("new branch");
    assert_eq!(head_branch(&topic), "topic");
    assert_eq!(
        git_out(&topic, &["rev-parse", "HEAD"]),
        git_out(fx.repo_dir.path(), &["rev-parse", "main"])
    );
    fx.workspace
        .remove_worktree(fx.base.path(), &topic)
        .await
        .expect("remove topic");
    run_in(fx.repo_dir.path(), &["git", "branch", "feature"]);
    let feature = create_on(&fx, "feature", "main").await.expect("existing");
    assert_eq!(head_branch(&feature), "feature");
    let busy = create_on(&fx, "main", "main")
        .await
        .expect_err("checked out");
    assert!(matches!(busy, AppError::Validation(msg) if msg.contains("already checked out")));
    let bad = create_on(&fx, "bad name", "main")
        .await
        .expect_err("invalid");
    assert!(matches!(bad, AppError::Validation(msg) if msg.contains("invalid branch name")));
}

#[tokio::test]
async fn sync_up_to_date_and_fast_forward() {
    let fx = open_git_workspace();
    let path = create_on(&fx, "topic", "main").await.expect("create");
    assert_eq!(sync_main(&fx, &path).await, SyncOutcome::UpToDate);
    commit_file(fx.repo_dir.path(), "next.txt", "next\n", "next");
    assert_eq!(
        sync_main(&fx, &path).await,
        SyncOutcome::FastForwarded { commits: 1 }
    );
    assert_eq!(
        git_out(&path, &["rev-parse", "HEAD"]),
        git_out(fx.repo_dir.path(), &["rev-parse", "main"])
    );
}

#[tokio::test]
async fn sync_diverged_and_dirty_leave_history() {
    let fx = open_git_workspace();
    let path = create_on(&fx, "topic", "main").await.expect("create");
    write_file(&path, "dirty.txt", "dirty\n");
    let dirty_head = git_out(&path, &["rev-parse", "HEAD"]);
    assert_eq!(sync_main(&fx, &path).await, SyncOutcome::Dirty);
    assert_eq!(git_out(&path, &["rev-parse", "HEAD"]), dirty_head);
    std::fs::remove_file(path.join("dirty.txt")).expect("clean dirty");
    commit_file(&path, "agent.txt", "agent\n", "agent");
    commit_file(fx.repo_dir.path(), "main.txt", "main\n", "main");
    let before = git_out(&path, &["rev-parse", "HEAD"]);
    assert_eq!(
        sync_main(&fx, &path).await,
        SyncOutcome::Diverged {
            ahead: 1,
            behind: 1
        }
    );
    assert_eq!(git_out(&path, &["rev-parse", "HEAD"]), before);
}

#[tokio::test]
async fn leftover_checkout_is_reused_or_refused_without_force() {
    let fx = open_git_workspace();
    let path = create_on(&fx, "topic", "main").await.expect("create");
    write_file(&path, "keep.txt", "keep\n");
    assert_eq!(
        create_on(&fx, "topic", "main").await.expect("reuse dirty"),
        path
    );
    assert_eq!(
        std::fs::read_to_string(path.join("keep.txt")).expect("keep"),
        "keep\n"
    );
    let busy = create_on(&fx, "other", "main")
        .await
        .expect_err("dirty leftover");
    let rel = path
        .strip_prefix(fx.base.path())
        .expect("zone-relative")
        .to_string_lossy()
        .replace('\\', "/");
    assert!(matches!(
        busy,
        AppError::Validation(msg)
            if msg.contains("uncommitted changes") && msg.contains(rel.as_str())
    ));
    assert!(path.join("keep.txt").exists());
    std::fs::remove_file(path.join("keep.txt")).expect("clean");
    assert_eq!(
        create_on(&fx, "topic", "main").await.expect("reuse clean"),
        path
    );
    assert_eq!(
        create_on(&fx, "other", "main")
            .await
            .expect("replace clean"),
        path
    );
    assert_eq!(head_branch(&path), "other");
}

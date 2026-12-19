//! Integration tests for [`kas_runtime::GitWorkspace`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::{AppError, Workspace};
use kas_domain::AgentName;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{git_out, init_git_repo, init_unborn_git_repo};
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

    assert!(
        worktree.exists(),
        "worktree path missing: {}",
        worktree.display()
    );
    assert_eq!(
        worktree,
        fx.base
            .path()
            .join("worktrees")
            .join(agent.as_str())
            .join(fx.repo_dir.path().file_name().expect("repo name"))
    );
    assert_eq!(
        git_out(worktree.as_path(), &["rev-parse", "--is-inside-work-tree"]),
        "true"
    );
    let branch = git_out(worktree.as_path(), &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert!(branch.starts_with("kas/"), "branch {branch}");
    assert!(branch.ends_with("/worker"), "branch {branch}");

    let outcome = drop_checkout(&fx, &worktree).await;
    assert_eq!(outcome, kas_app::WorktreeRemoval::Removed);
    assert!(
        !worktree.exists(),
        "worktree still present after remove: {}",
        worktree.display()
    );
    assert_ne!(
        git_out(
            fx.repo_dir.path(),
            &["rev-parse", "--verify", &format!("refs/heads/{branch}")],
        ),
        "",
        "branch must remain after worktree remove"
    );
}

#[tokio::test]
async fn two_projects_get_distinct_worktree_branches() {
    let fx = open_git_workspace();
    let agent = AgentName::new("worker").expect("agent name");
    let zone_a = tempdir().expect("zone a");
    let zone_b = tempdir().expect("zone b");

    let wt_a = fx
        .workspace
        .create_worktree(zone_a.path(), &agent, fx.repo_dir.path())
        .await
        .expect("worktree a");
    let wt_b = fx
        .workspace
        .create_worktree(zone_b.path(), &agent, fx.repo_dir.path())
        .await
        .expect("worktree b");
    let branch_a = git_out(wt_a.as_path(), &["rev-parse", "--abbrev-ref", "HEAD"]);
    let branch_b = git_out(wt_b.as_path(), &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_ne!(branch_a.trim(), branch_b.trim());
    assert!(branch_a.trim().starts_with("kas/"));
    assert!(branch_b.trim().starts_with("kas/"));
    assert!(branch_a.trim().ends_with("/worker"));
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
    let tracked = git_out(repo_dir.path(), &["ls-files"]);
    assert!(tracked.contains("README.md"));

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

    // Dirtiness uses `git status --porcelain` (locale-independent), not stderr text.
    let porcelain = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=normal"])
        .current_dir(&worktree)
        .env("LANG", "de_DE.UTF-8")
        .env("LC_ALL", "de_DE.UTF-8")
        .output()
        .expect("git status");
    assert!(porcelain.status.success());
    assert_ne!(String::from_utf8_lossy(&porcelain.stdout).trim(), "");

    let outcome = drop_checkout(&fx, &worktree).await;
    assert_eq!(outcome, kas_app::WorktreeRemoval::KeptWithChanges);
    assert!(worktree.exists(), "dirty worktree must stay");
    assert_eq!(
        std::fs::read_to_string(&dirty).expect("read dirty"),
        "local change\n"
    );
    assert_eq!(
        std::fs::read_to_string(&marker).expect("read main"),
        "main\n"
    );
    assert!(
        fx.repo_dir.path().join(".git").exists(),
        "main repo must stay intact"
    );
}

#[tokio::test]
async fn remove_refuses_path_outside_worktrees_base() {
    let fx = open_git_workspace();
    let err = fx
        .workspace
        .remove_worktree(fx.base.path(), fx.repo_dir.path())
        .await
        .expect_err("outside base");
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

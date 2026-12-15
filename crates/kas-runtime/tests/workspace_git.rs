//! Integration tests for [`kas_runtime::GitWorkspace`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::{AppError, Workspace};
use kas_domain::{AgentName, ProjectId};
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{init_git_repo, init_unborn_git_repo};
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;
use uuid::Uuid;

#[tokio::test]
async fn workspace_add_remove() {
    let repo_dir = tempdir().expect("repo tempdir");
    init_git_repo(repo_dir.path());

    let base = tempdir().expect("worktree base");
    let workspace = GitWorkspace::new(base.path().to_path_buf()).expect("GitWorkspace::new");
    let project = ProjectId::from_uuid(Uuid::from_u128(42));
    let agent = AgentName::new("worker").expect("agent name");

    let worktree = workspace
        .create_worktree(project, &agent, repo_dir.path())
        .await
        .expect("create_worktree");

    assert!(
        worktree.exists(),
        "worktree path missing: {}",
        worktree.display()
    );
    assert!(worktree.starts_with(base.path()), "worktree not under base");
    assert_eq!(
        git_output(worktree.as_path(), &["rev-parse", "--is-inside-work-tree"]).trim(),
        "true"
    );
    let short: String = project
        .as_uuid()
        .as_simple()
        .to_string()
        .chars()
        .take(8)
        .collect();
    assert_eq!(
        git_output(worktree.as_path(), &["rev-parse", "--abbrev-ref", "HEAD"]).trim(),
        format!("kas/{short}/worker")
    );

    workspace
        .remove_worktree(&worktree)
        .await
        .expect("remove_worktree");
    assert!(
        !worktree.exists(),
        "worktree still present after remove: {}",
        worktree.display()
    );
}

#[tokio::test]
async fn two_projects_get_distinct_worktree_branches() {
    let repo_dir = tempdir().expect("repo tempdir");
    init_git_repo(repo_dir.path());
    let base = tempdir().expect("worktree base");
    let workspace = GitWorkspace::new(base.path().to_path_buf()).expect("GitWorkspace::new");
    let agent = AgentName::new("worker").expect("agent name");
    let project_a =
        ProjectId::from_uuid(Uuid::from_u128(0x1111_0000_0000_0000_0000_0000_0000_0001));
    let project_b =
        ProjectId::from_uuid(Uuid::from_u128(0x2222_0000_0000_0000_0000_0000_0000_0002));

    let wt_a = workspace
        .create_worktree(project_a, &agent, repo_dir.path())
        .await
        .expect("worktree a");
    let wt_b = workspace
        .create_worktree(project_b, &agent, repo_dir.path())
        .await
        .expect("worktree b");
    let branch_a = git_output(wt_a.as_path(), &["rev-parse", "--abbrev-ref", "HEAD"]);
    let branch_b = git_output(wt_b.as_path(), &["rev-parse", "--abbrev-ref", "HEAD"]);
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
    assert!(
        Command::new("git")
            .args(["rev-parse", "--verify", "HEAD"])
            .current_dir(repo_dir.path())
            .status()
            .expect("status")
            .success()
    );
    let tracked = git_output(repo_dir.path(), &["ls-files"]);
    assert!(tracked.contains("README.md"));

    let err = workspace
        .create_first_commit(repo_dir.path())
        .await
        .expect_err("second");
    assert!(matches!(err, AppError::Validation(msg) if msg.contains("already has commits")));
}

fn git_output(cwd: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

//! Integration tests for [`kas_runtime::GitWorkspace`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::Workspace;
use kas_domain::{AgentName, ProjectId};
use kas_runtime::GitWorkspace;
use kas_runtime::testing::init_git_repo;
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
    assert_eq!(
        git_output(worktree.as_path(), &["rev-parse", "--abbrev-ref", "HEAD"]).trim(),
        "as/worker"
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

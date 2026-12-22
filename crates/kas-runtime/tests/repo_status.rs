//! Dirty file count without a network fetch.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::Workspace;
use kas_runtime::GitWorkspace;
use kas_runtime::testing::{init_git_repo, write_file};
use tempfile::tempdir;

#[tokio::test]
async fn repo_status_counts_dirty_files_without_upstream() {
    let repo = tempdir().expect("repo");
    init_git_repo(repo.path());
    let base = tempdir().expect("base");
    let workspace = GitWorkspace::new(base.path().to_path_buf()).expect("workspace");
    let clean = workspace.repo_status(repo.path()).await.expect("clean");
    assert_eq!(clean.dirty_files, 0);
    assert_eq!(clean.ahead, 0);
    assert_eq!(clean.behind, 0);

    write_file(repo.path(), "scratch.txt", "dirty");
    let dirty = workspace.repo_status(repo.path()).await.expect("dirty");
    assert!(dirty.dirty_files >= 1, "{dirty:?}");
    assert_eq!(dirty.ahead, 0);
    assert_eq!(dirty.behind, 0);
}

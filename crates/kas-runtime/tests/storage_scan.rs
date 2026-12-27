//! Filesystem accounting, cache nesting, symlink handling and safe removal.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{StorageScanner, Workspace};
use kas_domain::{AgentName, StorageItemKind};
use kas_runtime::testing::{git_out, init_git_repo};
use kas_runtime::{FsStorageScanner, GitWorkspace};
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn write_zone_ignore(zone: &Path) {
    fs::write(zone.join(".gitignore"), "*\n").unwrap();
}

async fn checkout_into(
    workspace: &GitWorkspace,
    zone: &Path,
    agent: &AgentName,
    repo: &Path,
) -> std::path::PathBuf {
    workspace
        .create_worktree(zone, agent, repo)
        .await
        .expect("worktree")
}

fn legacy_workspace() -> (tempfile::TempDir, GitWorkspace) {
    let legacy = tempdir().unwrap();
    let workspace = GitWorkspace::new(legacy.path().to_path_buf()).unwrap();
    (legacy, workspace)
}

#[tokio::test]
async fn scan_reports_sizes_nested_caches_and_zero_symlinks() {
    let repo = tempdir().unwrap();
    init_git_repo(repo.path());
    let zone = tempdir().unwrap();
    write_zone_ignore(zone.path());
    let (_legacy, workspace) = legacy_workspace();
    let agent = AgentName::new("worker").unwrap();
    let worktree = workspace
        .create_worktree(zone.path(), &agent, repo.path())
        .await
        .unwrap();
    fs::write(worktree.join(".gitignore"), "target/\n").unwrap();
    fs::create_dir_all(worktree.join("src").join("target")).unwrap();
    fs::write(
        worktree.join("src").join("target").join("blob"),
        vec![1_u8; 4096],
    )
    .unwrap();
    let outside = tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"keep").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path().join("secret"), zone.path().join("link")).unwrap();

    let snapshot = FsStorageScanner::new()
        .scan(
            zone.path(),
            None,
            &[kas_app::RepoDefaultBranch {
                repo_path: repo.path().to_path_buf(),
                default_branch: "main".into(),
            }],
        )
        .await
        .unwrap();
    let worktree_item = snapshot
        .items
        .iter()
        .find(|item| item.kind == StorageItemKind::Worktree)
        .unwrap();
    assert!(worktree_item.bytes > 0);
    assert!(snapshot.volume_total_bytes > 0);
    assert!(snapshot.volume_free_bytes > 0);
    let space = FsStorageScanner::new().volume_space(zone.path()).await;
    assert_eq!(space.1, snapshot.volume_total_bytes);
    assert!(
        worktree_item
            .children
            .iter()
            .any(|child| child.kind == StorageItemKind::Cache && child.rel_path.ends_with("target"))
    );
    #[cfg(unix)]
    {
        let link = snapshot
            .items
            .iter()
            .find(|item| item.rel_path == "link")
            .unwrap();
        assert_eq!(link.bytes, 0);
    }
}

#[tokio::test]
async fn scan_reports_volume_bytes_when_the_zone_folder_is_missing() {
    let root = tempdir().unwrap();
    let zone = root.path().join(".kas");
    assert!(!zone.exists());
    let snapshot = FsStorageScanner::new()
        .scan(&zone, None, &[])
        .await
        .unwrap();
    let space = FsStorageScanner::new().volume_space(root.path()).await;
    assert!(snapshot.volume_total_bytes > 0);
    assert!(snapshot.volume_free_bytes > 0);
    assert_eq!(snapshot.volume_total_bytes, space.1);
}

#[tokio::test]
async fn gitignore_keeps_project_status_clean_after_zone_checkout() {
    let repo = tempdir().unwrap();
    init_git_repo(repo.path());
    let zone = repo.path().join(".kas");
    fs::create_dir_all(&zone).unwrap();
    write_zone_ignore(&zone);
    let (_legacy, workspace) = legacy_workspace();
    let agent = AgentName::new("qa").unwrap();
    workspace
        .create_worktree(&zone, &agent, repo.path())
        .await
        .unwrap();
    let status = git_out(repo.path(), &["status", "--porcelain"]);
    assert!(
        status.is_empty(),
        "project status should stay clean: {status}"
    );
}

#[tokio::test]
async fn remove_under_refuses_outside_and_does_not_follow_symlinks() {
    let zone = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let secret = outside.path().join("secret");
    fs::write(&secret, b"keep").unwrap();
    let scanner = FsStorageScanner::new();
    let err = scanner
        .remove_under(zone.path(), &secret)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("outside") || err.to_string().contains("refusing"));
    assert!(secret.exists());

    #[cfg(unix)]
    {
        let link = zone.path().join("link");
        std::os::unix::fs::symlink(&secret, &link).unwrap();
        scanner.remove_under(zone.path(), &link).await.unwrap();
        assert!(!link.exists());
        assert!(secret.exists());
    }
}

#[tokio::test]
async fn unmerged_uses_each_repo_default_branch() {
    let backend = tempdir().unwrap();
    init_git_repo(backend.path());
    let frontend = tempdir().unwrap();
    init_git_repo(frontend.path());
    kas_runtime::testing::run_in(frontend.path(), &["git", "branch", "-m", "develop"]);
    let zone = tempdir().unwrap();
    fs::write(zone.path().join(".gitignore"), "*\n").unwrap();
    let (_legacy, workspace) = legacy_workspace();
    let agent = AgentName::new("qa-multi").expect("agent");
    let backend_wt = checkout_into(&workspace, zone.path(), &agent, backend.path()).await;
    let frontend_wt = checkout_into(&workspace, zone.path(), &agent, frontend.path()).await;
    fs::write(backend_wt.join("extra.txt"), "ahead\n").unwrap();
    kas_runtime::testing::run_in(&backend_wt, &["git", "add", "extra.txt"]);
    kas_runtime::testing::run_in(&backend_wt, &["git", "commit", "-m", "ahead"]);
    let snapshot = FsStorageScanner::new()
        .scan(
            zone.path(),
            None,
            &[
                kas_app::RepoDefaultBranch {
                    repo_path: backend.path().to_path_buf(),
                    default_branch: "main".into(),
                },
                kas_app::RepoDefaultBranch {
                    repo_path: frontend.path().to_path_buf(),
                    default_branch: "develop".into(),
                },
            ],
        )
        .await
        .unwrap();
    let backend_item = snapshot
        .items
        .iter()
        .find(|item| item.abs_path == backend_wt)
        .expect("backend worktree");
    let frontend_item = snapshot
        .items
        .iter()
        .find(|item| item.abs_path == frontend_wt)
        .expect("frontend worktree");
    assert!(backend_item.unmerged, "backend commit is ahead of main");
    assert!(
        !frontend_item.unmerged,
        "frontend checkout still matches develop"
    );
}

#[tokio::test]
async fn only_ignored_directories_without_tracked_or_env_files_are_build_output() {
    let repo = tempdir().unwrap();
    init_git_repo(repo.path());
    let root = repo.path();
    fs::write(root.join(".gitignore"), "target/\nignored/\n").unwrap();
    for dir in ["target", "ignored", "kept/target", "plain"] {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(root.join(dir).join("file"), "x").unwrap();
    }
    let _ = git_out(root, &["add", "-f", "kept/target/file"]);
    fs::write(root.join("ignored/.env.local"), "x").unwrap();
    let scanner = FsStorageScanner::new();

    let check = |dir: &str| {
        let dir = root.join(dir);
        let scanner = &scanner;
        async move { scanner.is_build_output(root, &dir).await }
    };

    assert!(check("target").await);
    assert!(!check("ignored").await, "holds an env file");
    assert!(!check("kept/target").await, "holds a tracked file");
    assert!(!check("plain").await, "not ignored");
    assert!(!check("").await, "the checkout itself");
    assert!(!check("missing").await);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("target"), root.join("ignored-link")).unwrap();
        fs::write(root.join(".gitignore"), "target/\nignored/\nignored-link\n").unwrap();
        assert!(!check("ignored-link").await, "a symlink is never followed");
    }
}

#[tokio::test]
async fn scan_does_not_offer_idle_agent_folders() {
    let zone = tempdir().unwrap();
    write_zone_ignore(zone.path());
    fs::create_dir_all(zone.path().join("idle").join("worker")).unwrap();
    let snapshot = FsStorageScanner::new()
        .scan(zone.path(), None, &[])
        .await
        .unwrap();
    assert_eq!(snapshot.items, []);
}

/// A worktree whose repository ignores `target/` and `build/`, with a tracked `src/dist`.
async fn worktree_with_folders() -> (tempfile::TempDir, tempfile::TempDir, std::path::PathBuf) {
    let repo = tempdir().unwrap();
    init_git_repo(repo.path());
    fs::write(repo.path().join(".gitignore"), "target/\nbuild/\n").unwrap();
    fs::create_dir_all(repo.path().join("src/dist")).unwrap();
    fs::write(repo.path().join("src/dist/pack.rs"), "source").unwrap();
    fs::create_dir_all(repo.path().join("build")).unwrap();
    fs::write(repo.path().join("build/kept.sh"), "tracked").unwrap();
    kas_runtime::testing::run_in(repo.path(), &["git", "add", ".gitignore", "src"]);
    kas_runtime::testing::run_in(repo.path(), &["git", "add", "--force", "build/kept.sh"]);
    kas_runtime::testing::run_in(repo.path(), &["git", "commit", "-m", "folders"]);
    let zone = tempdir().unwrap();
    write_zone_ignore(zone.path());
    let (_legacy, workspace) = legacy_workspace();
    let agent = AgentName::new("worker").unwrap();
    let worktree = checkout_into(&workspace, zone.path(), &agent, repo.path()).await;
    fs::create_dir_all(worktree.join("target")).unwrap();
    fs::write(worktree.join("target/blob"), "output").unwrap();
    fs::write(
        worktree.join("build/output"),
        "ignored next to a tracked file",
    )
    .unwrap();
    fs::create_dir_all(worktree.join("src/node_modules")).unwrap();
    fs::write(
        worktree.join("src/node_modules/notes"),
        "untracked, not ignored",
    )
    .unwrap();
    (repo, zone, worktree)
}

async fn caches(zone: &Path) -> Vec<String> {
    let snapshot = FsStorageScanner::new().scan(zone, None, &[]).await.unwrap();
    snapshot
        .items
        .iter()
        .flat_map(|item| &item.children)
        .map(|cache| {
            cache
                .abs_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[tokio::test]
async fn only_ignored_folders_without_tracked_files_are_caches() {
    let (_repo, zone, worktree) = worktree_with_folders().await;
    let scanner = FsStorageScanner::new();

    assert_eq!(caches(zone.path()).await, ["target"]);
    assert!(
        scanner
            .is_build_output(&worktree, &worktree.join("target"))
            .await
    );
    for kept in ["src/dist", "build", "src/node_modules"] {
        let dir = worktree.join(kept);
        assert!(!scanner.is_build_output(&worktree, &dir).await, "{kept}");
    }
}

#[tokio::test]
async fn a_folder_that_gains_a_tracked_file_after_the_scan_is_refused() {
    let (_repo, zone, worktree) = worktree_with_folders().await;
    assert_eq!(caches(zone.path()).await, ["target"]);

    kas_runtime::testing::run_in(&worktree, &["git", "add", "--force", "target/blob"]);

    let target = worktree.join("target");
    assert!(
        !FsStorageScanner::new()
            .is_build_output(&worktree, &target)
            .await
    );
}

#[tokio::test]
async fn without_a_git_checkout_nothing_is_a_cache() {
    // Inside a repository that ignores everything here: git must not answer for it.
    let repo = tempdir().unwrap();
    init_git_repo(repo.path());
    let zone = repo.path().join(".kas");
    let folder = zone.join("worktrees/worker/app/target");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("blob"), "who knows").unwrap();
    write_zone_ignore(&zone);

    assert_eq!(caches(&zone).await, Vec::<String>::new());
    let worktree = zone.join("worktrees/worker/app");
    assert!(
        !FsStorageScanner::new()
            .is_build_output(&worktree, &folder)
            .await
    );
}

//! Filesystem walk, allocated sizes and safe removal for a project storage zone.

mod build_output;
mod facts;
mod remove;
mod size;
mod volume;
mod walk;

use crate::RuntimeError;
use crate::git::helpers::SNAPSHOT_SUFFIX;
use kas_app::{AppError, AppResult, RepoDefaultBranch, ScanSnapshot, ScannedNode, StorageScanner};
use kas_domain::StorageItemKind;
use std::path::Path;

/// Production [`StorageScanner`]: allocated sizes, one filesystem, no symlink following.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsStorageScanner;

impl FsStorageScanner {
    /// Builds a scanner. No state is kept between walks.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl StorageScanner for FsStorageScanner {
    async fn scan(
        &self,
        zone: &Path,
        legacy: Option<&Path>,
        branches: &[RepoDefaultBranch],
    ) -> AppResult<ScanSnapshot> {
        let zone = zone.to_path_buf();
        let legacy = legacy.map(Path::to_path_buf);
        let branches = branches.to_vec();
        let mut snapshot =
            tokio::task::spawn_blocking(move || walk::scan_zone_fs(&zone, legacy.as_deref()))
                .await
                .map_err(|err| AppError::Runtime(format!("storage scan task: {err}")))?
                .map_err(AppError::from)?;
        fill_worktree_facts(&mut snapshot.items, &branches).await;
        keep_only_build_output(&mut snapshot.items).await;
        Ok(snapshot)
    }

    async fn remove_under(&self, zone: &Path, target: &Path) -> AppResult<u64> {
        let zone = zone.to_path_buf();
        let target = target.to_path_buf();
        tokio::task::spawn_blocking(move || remove::remove_under(&zone, &target))
            .await
            .map_err(|err| AppError::Runtime(format!("storage remove task: {err}")))?
    }

    async fn is_build_output(&self, worktree: &Path, dir: &Path) -> bool {
        build_output::is_build_output(worktree, dir).await
    }

    fn move_aside(&self, from: &Path, to: &Path) -> AppResult<()> {
        std::fs::rename(from, to).map_err(|source| {
            AppError::from(RuntimeError::io(format!("move {}", from.display()), source))
        })
    }

    async fn ensure_dir(&self, path: &Path) -> AppResult<()> {
        tokio::fs::create_dir_all(path).await.map_err(|source| {
            AppError::from(RuntimeError::io(
                format!("create {}", path.display()),
                source,
            ))
        })
    }

    fn different_volume(&self, a: &Path, b: &Path) -> bool {
        volume::different_volume(a, b)
    }

    async fn volume_space(&self, path: &Path) -> (u64, u64) {
        let path = path.to_path_buf();
        tokio::task::spawn_blocking(move || volume::volume_space(&path))
            .await
            .unwrap_or((0, 0))
    }
}

async fn fill_worktree_facts(items: &mut [ScannedNode], branches: &[RepoDefaultBranch]) {
    for item in items {
        if item.kind != StorageItemKind::Worktree {
            continue;
        }
        let branch = branch_for_worktree(&item.abs_path, branches);
        let (dirty, unmerged) = facts::worktree_facts(&item.abs_path, branch).await;
        item.dirty = dirty;
        // A detached read-only snapshot has no branch of its own, so it never holds unmerged work.
        item.unmerged = unmerged && !is_snapshot(&item.abs_path);
    }
}

/// The walk picks cache folders by name; only those git calls build output stay listed. The
/// others count as part of their worktree.
async fn keep_only_build_output(items: &mut [ScannedNode]) {
    for item in items {
        if item.kind != StorageItemKind::Worktree || item.children.is_empty() {
            continue;
        }
        let dirs: Vec<_> = item
            .children
            .iter()
            .map(|child| child.abs_path.clone())
            .collect();
        let outputs = build_output::build_outputs(&item.abs_path, &dirs).await;
        item.children
            .retain(|child| outputs.contains(&child.abs_path));
    }
}

fn is_snapshot(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(SNAPSHOT_SUFFIX))
}

fn branch_for_worktree<'a>(worktree: &Path, branches: &'a [RepoDefaultBranch]) -> Option<&'a str> {
    let dir = worktree.file_name()?;
    branches.iter().find_map(|item| {
        (item.repo_path.file_name() == Some(dir)).then_some(item.default_branch.as_str())
    })
}

//! Scriptable [`FolderScanner`] fake.

use crate::ports::{FolderScan, FolderScanner};
use crate::{AppError, AppResult};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// In-memory folder scanner driven by scripted responses.
#[derive(Default)]
pub struct FakeFolderScanner {
    scripts: Mutex<HashMap<PathBuf, AppResult<FolderScan>>>,
}

impl FakeFolderScanner {
    /// Creates an empty fake with no scripts.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Scripts the next `scan` result for `root` (compared after canonicalize when possible).
    pub fn script(&self, root: PathBuf, result: AppResult<FolderScan>) {
        let key = std::fs::canonicalize(&root).unwrap_or(root);
        self.scripts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key, result);
    }

    /// Scripts a successful scan for `root`.
    pub fn script_ok(&self, scan: FolderScan) {
        let root = scan.root.clone();
        self.script(root, Ok(scan));
    }
}

#[async_trait::async_trait]
impl FolderScanner for FakeFolderScanner {
    async fn scan(&self, root: &Path) -> AppResult<FolderScan> {
        let key = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let mut scripts = self
            .scripts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(result) = scripts.remove(&key) {
            return result;
        }
        if let Some(result) = scripts.remove(root) {
            return result;
        }
        drop(scripts);
        if !root.exists() {
            return Err(AppError::Validation(format!(
                "path does not exist: {}",
                root.display()
            )));
        }
        if !root.is_dir() {
            return Err(AppError::Validation(format!(
                "path is not a directory: {}",
                root.display()
            )));
        }
        // Convenience default for agent tests: treat a root `.git` as a single repo.
        let canonical = std::fs::canonicalize(root).map_err(|source| {
            AppError::Runtime(format!("canonicalize {}: {source}", root.display()))
        })?;
        let mut repos = Vec::new();
        let root_is_repo = canonical.join(".git").exists();
        if root_is_repo {
            repos.push(crate::ports::DetectedRepo {
                path: canonical.clone(),
                default_branch: Some("main".into()),
                has_commits: heads_ref_exists(&canonical),
                remote: None,
            });
        }
        Ok(FolderScan {
            root: canonical,
            root_is_repo,
            repos,
            has_other_files: false,
        })
    }
}

fn heads_ref_exists(root: &Path) -> bool {
    let heads = root.join(".git").join("refs").join("heads");
    std::fs::read_dir(heads).is_ok_and(|mut entries| entries.any(|entry| entry.is_ok()))
}

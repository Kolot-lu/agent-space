//! Folder scan port: detect git repos inside a project root.

use crate::AppResult;
use std::path::{Path, PathBuf};

/// A git repository found under a scanned folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedRepo {
    /// Absolute path of the working copy.
    pub path: PathBuf,
    /// Default branch from `git symbolic-ref`, when available.
    pub default_branch: Option<String>,
    /// Whether `HEAD` resolves (false for an unborn repository).
    pub has_commits: bool,
    /// `origin` URL with credentials stripped, when configured.
    pub remote: Option<String>,
}

/// Result of scanning a folder for git repositories and other files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderScan {
    /// Canonical absolute path of the scanned root.
    pub root: PathBuf,
    /// Whether the root itself is a git repository.
    pub root_is_repo: bool,
    /// Detected repos: root first when it is a repo, then nested by path.
    pub repos: Vec<DetectedRepo>,
    /// Non-hidden regular files outside any detected repo.
    pub has_other_files: bool,
}

/// Walks a folder tree and reports git repositories and loose files.
#[async_trait::async_trait]
pub trait FolderScanner: Send + Sync {
    /// Scans `root` up to depth 3; does not descend into found repos, `node_modules`,
    /// `target`, `.git`, or hidden directories, and never follows symlinks.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when `root` is missing or not a directory,
    /// or [`crate::AppError::Runtime`] on filesystem failures.
    async fn scan(&self, root: &Path) -> AppResult<FolderScan>;
}

//! [`FolderScanner`](kas_app::FolderScanner) over the local filesystem and git.

use super::cmd::git;
use crate::RuntimeError;
use kas_app::{AppError, AppResult, DetectedRepo, FolderScan, FolderScanner};
use kas_domain::plain_path;
use std::path::{Path, PathBuf};

/// Maximum directory entries visited in one scan.
const MAX_VISITED: usize = 20_000;
/// Maximum descent depth from the scanned root (root = 0).
const MAX_DEPTH: usize = 3;

/// Scans folders for git repositories without following symlinks below the root.
#[derive(Debug, Default, Clone, Copy)]
pub struct GitFolderScanner;

impl GitFolderScanner {
    /// Creates a scanner.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl FolderScanner for GitFolderScanner {
    async fn scan(&self, root: &Path) -> AppResult<FolderScan> {
        scan_folder(root).await.map_err(|err| match err {
            ScanError::Validation(message) => AppError::Validation(message),
            ScanError::Runtime(err) => AppError::from(err),
        })
    }
}

enum ScanError {
    Validation(String),
    Runtime(RuntimeError),
}

impl From<RuntimeError> for ScanError {
    fn from(value: RuntimeError) -> Self {
        Self::Runtime(value)
    }
}

/// Filesystem discovery result before async git probes.
struct Discovered {
    root: PathBuf,
    repo_paths: Vec<PathBuf>,
    has_other_files: bool,
}

async fn scan_folder(root: &Path) -> Result<FolderScan, ScanError> {
    let root = root.to_path_buf();
    let discovered = tokio::task::spawn_blocking(move || discover(root))
        .await
        .map_err(|source| RuntimeError::message(format!("folder scan join: {source}")))??;

    let mut repos = Vec::with_capacity(discovered.repo_paths.len());
    for path in discovered.repo_paths {
        repos.push(inspect_repo(&path).await?);
    }

    let canonical = discovered.root;
    let root_is_repo = repos.iter().any(|repo| repo.path == canonical);
    repos.sort_by(
        |left, right| match (left.path == canonical, right.path == canonical) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => left.path.cmp(&right.path),
        },
    );

    Ok(FolderScan {
        root: canonical,
        root_is_repo,
        repos,
        has_other_files: discovered.has_other_files,
    })
}

/// Resolves the root (following a top-level symlink) and walks without following nested links.
///
/// Takes [`PathBuf`] by value so [`tokio::task::spawn_blocking`] can own the path.
#[allow(clippy::needless_pass_by_value)]
fn discover(root: PathBuf) -> Result<Discovered, ScanError> {
    if !root.exists() {
        return Err(ScanError::Validation(format!(
            "path does not exist: {}",
            root.display()
        )));
    }
    let canonical = std::fs::canonicalize(&root)
        .map_err(|source| RuntimeError::io(format!("canonicalize {}", root.display()), source))?;
    let meta = std::fs::metadata(&canonical)
        .map_err(|source| RuntimeError::io(format!("stat {}", canonical.display()), source))?;
    if !meta.is_dir() {
        return Err(ScanError::Validation(format!(
            "path is not a directory: {}",
            root.display()
        )));
    }

    let mut repo_paths = Vec::new();
    let mut has_other_files = false;
    let mut visited = 0usize;
    walk(
        &canonical,
        0,
        &mut repo_paths,
        &mut has_other_files,
        &mut visited,
    )?;
    Ok(Discovered {
        root: plain_path(&canonical),
        repo_paths: repo_paths.iter().map(|path| plain_path(path)).collect(),
        has_other_files,
    })
}

fn walk(
    path: &Path,
    depth: usize,
    repo_paths: &mut Vec<PathBuf>,
    has_other_files: &mut bool,
    visited: &mut usize,
) -> Result<(), ScanError> {
    if *visited >= MAX_VISITED {
        return Ok(());
    }
    *visited += 1;

    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Ok(());
    };
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_file() {
        if !is_hidden_name(path) {
            *has_other_files = true;
        }
        return Ok(());
    }
    if !meta.is_dir() {
        return Ok(());
    }

    if is_git_repo(path) {
        repo_paths.push(path.to_path_buf());
        return Ok(());
    }

    if depth >= MAX_DEPTH {
        return Ok(());
    }

    let Ok(entries) = std::fs::read_dir(path) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        if *visited >= MAX_VISITED {
            break;
        }
        let child = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if should_skip_dir(&name) {
            *visited += 1;
            continue;
        }
        let Ok(child_meta) = std::fs::symlink_metadata(&child) else {
            continue;
        };
        if child_meta.file_type().is_symlink() {
            *visited += 1;
            continue;
        }
        if child_meta.is_file() {
            if *visited >= MAX_VISITED {
                break;
            }
            *visited += 1;
            if !name.starts_with('.') {
                *has_other_files = true;
            }
            continue;
        }
        if child_meta.is_dir() {
            walk(&child, depth + 1, repo_paths, has_other_files, visited)?;
        }
    }
    Ok(())
}

fn should_skip_dir(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules" || name == "target" || name == ".git"
}

fn is_hidden_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'))
}

fn is_git_repo(path: &Path) -> bool {
    let dot_git = path.join(".git");
    matches!(std::fs::symlink_metadata(&dot_git), Ok(meta) if !meta.file_type().is_symlink() && (meta.is_dir() || meta.is_file()))
}

async fn inspect_repo(path: &Path) -> Result<DetectedRepo, ScanError> {
    let has_commits = git(path, &["rev-parse", "--verify", "HEAD"]).await.is_ok();
    let default_branch = git(path, &["symbolic-ref", "--short", "HEAD"])
        .await
        .ok()
        .map(|branch| branch.trim().to_owned())
        .filter(|branch| !branch.is_empty());
    let remote = git(path, &["remote", "get-url", "origin"])
        .await
        .ok()
        .map(|url| strip_credentials(url.trim()))
        .filter(|url| !url.is_empty());
    Ok(DetectedRepo {
        path: path.to_path_buf(),
        default_branch,
        has_commits,
        remote,
    })
}

/// Drops userinfo from `scheme://user:pass@host/...`; leaves scp-style URLs unchanged.
///
/// Only looks for `@` inside the authority (before the first `/`, `?`, or `#`).
pub(crate) fn strip_credentials(url: &str) -> String {
    let Some(scheme_sep) = url.find("://") else {
        return url.to_owned();
    };
    let after_scheme = scheme_sep + 3;
    let rest = &url[after_scheme..];
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    let Some(at) = authority.rfind('@') else {
        return url.to_owned();
    };
    format!(
        "{}{}{}",
        &url[..after_scheme],
        &authority[at + 1..],
        &rest[auth_end..]
    )
}

#[cfg(test)]
mod tests {
    use super::strip_credentials;

    #[test]
    fn strips_https_userinfo() {
        assert_eq!(
            strip_credentials("https://user:tok@host/r.git"),
            "https://host/r.git"
        );
    }

    #[test]
    fn keeps_at_in_path() {
        assert_eq!(
            strip_credentials("https://host/team@x/repo.git"),
            "https://host/team@x/repo.git"
        );
    }

    #[test]
    fn keeps_scp_style() {
        assert_eq!(
            strip_credentials("git@host:path/repo.git"),
            "git@host:path/repo.git"
        );
    }
}

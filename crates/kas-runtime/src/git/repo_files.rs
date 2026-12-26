//! [`RepoFiles`](kas_app::ports::RepoFiles) over a local git checkout.

use super::cmd::{git, git_raw};
use kas_app::ports::RepoFiles;
use kas_app::{AppError, AppResult};
use kas_domain::BlobHash;
use std::path::{Component, Path, PathBuf};

/// Bytes probed for a NUL when classifying a file as binary.
const BINARY_PROBE: usize = 8 * 1024;

/// Reads tracked paths, blob ids and file text from a git working tree.
#[derive(Debug, Default, Clone, Copy)]
pub struct GitRepoFiles;

impl GitRepoFiles {
    /// Creates a reader.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl RepoFiles for GitRepoFiles {
    async fn tracked(&self, root: &Path) -> AppResult<Vec<(String, BlobHash)>> {
        let stdout = git(root, &["ls-files", "-s", "-z"])
            .await
            .map_err(AppError::from)?;
        parse_ls_files(&stdout)
    }

    async fn read(&self, root: &Path, path: &str, max_bytes: u64) -> AppResult<Option<String>> {
        let full = resolve_under(root, path)?;
        read_text(&full, max_bytes).await
    }

    async fn tree_hash(&self, root: &Path, dir: &str) -> AppResult<Option<String>> {
        tree_hash(root, dir).await
    }

    async fn log_subjects(&self, root: &Path, limit: usize) -> AppResult<Vec<String>> {
        let count = format!("--max-count={limit}");
        // A repo without commits has no HEAD; that is an empty history, not an error.
        let Ok(stdout) = git(root, &["log", &count, "--format=%s"]).await else {
            return Ok(Vec::new());
        };
        Ok(stdout.lines().map(str::to_owned).collect())
    }
}

fn parse_ls_files(stdout: &str) -> AppResult<Vec<(String, BlobHash)>> {
    let mut files = Vec::new();
    for record in stdout.split('\0') {
        if record.is_empty() {
            continue;
        }
        let Some((meta, path)) = record.split_once('\t') else {
            continue;
        };
        let mut parts = meta.split_whitespace();
        let Some(mode) = parts.next() else {
            continue;
        };
        let Some(hash) = parts.next() else {
            continue;
        };
        if mode != "100644" && mode != "100755" {
            continue;
        }
        let blob = BlobHash::new(hash).map_err(AppError::from)?;
        files.push((path.replace('\\', "/"), blob));
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(files)
}

pub(crate) fn resolve_under(root: &Path, path: &str) -> AppResult<PathBuf> {
    if path.is_empty() {
        return Err(AppError::Validation("path is empty".into()));
    }
    let candidate = Path::new(path);
    if candidate.is_absolute() {
        return Err(AppError::Validation(
            "path must be repo-relative, not absolute".into(),
        ));
    }
    if candidate
        .components()
        .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_)))
    {
        return Err(AppError::Validation(
            "path must not contain `..` or a Windows prefix".into(),
        ));
    }
    Ok(root.join(candidate))
}

async fn read_text(full: &Path, max_bytes: u64) -> AppResult<Option<String>> {
    let meta = match tokio::fs::metadata(full).await {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(AppError::Runtime(format!("stat {}: {err}", full.display())));
        }
    };
    if !meta.is_file() || meta.len() > max_bytes {
        return Ok(None);
    }
    let bytes = tokio::fs::read(full)
        .await
        .map_err(|err| AppError::Runtime(format!("read {}: {err}", full.display())))?;
    if bytes.iter().take(BINARY_PROBE).any(|byte| *byte == 0) {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

async fn tree_hash(root: &Path, dir: &str) -> AppResult<Option<String>> {
    let inside = git_raw(root, &["rev-parse", "--is-inside-work-tree"], &[])
        .await
        .map_err(AppError::from)?;
    if !inside.status_success {
        return Err(AppError::Runtime(format!(
            "git rev-parse --is-inside-work-tree failed: {}",
            inside.stderr
        )));
    }
    let spec = if dir.is_empty() {
        "HEAD^{tree}".to_owned()
    } else {
        format!("HEAD:{dir}")
    };
    let result = git_raw(root, &["rev-parse", "--verify", &spec], &[])
        .await
        .map_err(AppError::from)?;
    if !result.status_success {
        return Ok(None);
    }
    let hash = result.stdout.trim();
    if hash.is_empty() {
        Ok(None)
    } else {
        Ok(Some(hash.to_owned()))
    }
}

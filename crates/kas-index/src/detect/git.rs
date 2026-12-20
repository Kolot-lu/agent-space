//! Reads `.git/HEAD` and `.git/config` as text. Does not invoke the git binary.

use super::git_cfg::parse_remotes;
use super::walk::{MAX_FILE_BYTES, read_text};
use crate::error::IndexError;
use std::fs;
use std::path::{Path, PathBuf};

/// Git remotes and default branch discovered from on-disk metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitInfo {
    /// Branch named by `HEAD`, when it is a symbolic ref.
    pub default_branch: Option<String>,
    /// Remote name and URL with userinfo stripped.
    pub remotes: Vec<(String, String)>,
}

/// Loads git metadata for `root`, following a worktree `.git` file.
pub(crate) fn detect_git(root: &Path) -> Result<Option<GitInfo>, IndexError> {
    let Some(git_dir) = resolve_git_dir(root)? else {
        return Ok(None);
    };
    let default_branch = read_head_branch(&git_dir)?;
    let remotes = read_remotes(&git_dir)?;
    Ok(Some(GitInfo {
        default_branch,
        remotes,
    }))
}

fn resolve_git_dir(root: &Path) -> Result<Option<PathBuf>, IndexError> {
    let git_path = root.join(".git");
    let meta = match fs::symlink_metadata(&git_path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(IndexError::io(&git_path, err)),
    };
    if meta.is_dir() {
        return Ok(Some(git_path));
    }
    if !meta.is_file() {
        return Ok(None);
    }
    let Some(text) = read_optional(&git_path)? else {
        return Ok(None);
    };
    let Some(gitdir) = parse_gitdir_line(&text) else {
        return Ok(None);
    };
    Ok(Some(if gitdir.is_absolute() {
        gitdir
    } else {
        root.join(gitdir)
    }))
}

fn parse_gitdir_line(text: &str) -> Option<PathBuf> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("gitdir:") {
            let path = rest.trim();
            if !path.is_empty() {
                return Some(PathBuf::from(path));
            }
        }
    }
    None
}

fn read_head_branch(git_dir: &Path) -> Result<Option<String>, IndexError> {
    let Some(text) = read_optional(&git_dir.join("HEAD"))? else {
        return Ok(None);
    };
    let line = text.lines().next().unwrap_or("").trim();
    let Some(rest) = line.strip_prefix("ref:") else {
        return Ok(None);
    };
    let name = rest
        .trim()
        .strip_prefix("refs/heads/")
        .unwrap_or(rest.trim());
    if name.is_empty() {
        Ok(None)
    } else {
        Ok(Some(name.to_owned()))
    }
}

fn read_remotes(git_dir: &Path) -> Result<Vec<(String, String)>, IndexError> {
    if let Some(text) = read_optional(&git_dir.join("config"))? {
        return Ok(parse_remotes(&text));
    }
    let Some(common) = read_optional(&git_dir.join("commondir"))? else {
        return Ok(Vec::new());
    };
    let Some(text) = read_optional(&git_dir.join(common.trim()).join("config"))? else {
        return Ok(Vec::new());
    };
    Ok(parse_remotes(&text))
}

fn read_optional(path: &Path) -> Result<Option<String>, IndexError> {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(IndexError::io(path, err)),
    };
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return Ok(None);
    }
    read_text(path, meta.len())
}

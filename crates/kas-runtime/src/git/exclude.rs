//! Shared `.git/info/exclude` updates for untracked worktree files.

use kas_app::{AppError, AppResult};
use std::fs;
use std::path::{Path, PathBuf};

/// Appends `line` to the worktree's git `info/exclude` when it is not already listed.
pub(crate) fn add_exclude(worktree: &Path, line: &str) -> AppResult<()> {
    let exclude = exclude_path(worktree)?;
    if let Some(parent) = exclude.parent() {
        fs::create_dir_all(parent).map_err(|err| runtime("create git info", &err))?;
    }
    let existing = fs::read_to_string(&exclude).unwrap_or_default();
    if existing.lines().any(|item| item.trim() == line) {
        return Ok(());
    }
    let mut next = existing;
    if !next.is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    next.push_str(line);
    next.push('\n');
    fs::write(&exclude, next).map_err(|err| runtime("write git exclude", &err))
}

/// Path of `info/exclude` for `worktree`. Linked worktrees follow `commondir`.
pub(crate) fn exclude_path(worktree: &Path) -> AppResult<PathBuf> {
    let git = worktree.join(".git");
    if git.is_dir() {
        return Ok(git.join("info").join("exclude"));
    }
    if git.is_file() {
        let gitdir = read_gitdir(worktree, &git)?;
        return Ok(common_git_dir(&gitdir).join("info").join("exclude"));
    }
    Err(AppError::Validation("worktree has no .git".into()))
}

fn read_gitdir(worktree: &Path, git: &Path) -> AppResult<PathBuf> {
    let text = fs::read_to_string(git).map_err(|err| runtime("read worktree git file", &err))?;
    let gitdir = text
        .lines()
        .find_map(|line| line.strip_prefix("gitdir:"))
        .map(str::trim)
        .ok_or_else(|| AppError::Validation("worktree .git file has no gitdir".into()))?;
    let gitdir = Path::new(gitdir);
    if gitdir.is_absolute() {
        Ok(gitdir.to_path_buf())
    } else {
        Ok(worktree.join(gitdir))
    }
}

fn common_git_dir(gitdir: &Path) -> PathBuf {
    let marker = gitdir.join("commondir");
    let Ok(text) = fs::read_to_string(&marker) else {
        return gitdir.to_path_buf();
    };
    let common = text.trim();
    if common.is_empty() {
        return gitdir.to_path_buf();
    }
    let common = Path::new(common);
    if common.is_absolute() {
        common.to_path_buf()
    } else {
        gitdir.join(common)
    }
}

fn runtime(context: &str, err: &std::io::Error) -> AppError {
    AppError::Runtime(format!("{context}: {err}"))
}

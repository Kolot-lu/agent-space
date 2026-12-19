//! Shared `git diff --numstat` parsing for review and checkpoints.

use super::cmd::{git, git_with_env};
use kas_app::{AppError, AppResult, FileChange};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::Path;

/// Untracked text files larger than this are reported as binary with 0/0 lines.
const UNTRACKED_READ_CAP: u64 = 2 * 1024 * 1024;
/// NUL in this prefix marks an untracked file as binary.
const BINARY_PROBE: usize = 8 * 1024;

/// Runs `git` with `args` and returns stdout (numstat text).
pub(super) async fn diff_numstat(cwd: &Path, args: &[&str]) -> AppResult<String> {
    git(cwd, args).await.map_err(AppError::from)
}

/// Merges numstat lines into `into`, summing stats for duplicate paths.
pub(super) fn merge_numstat(into: &mut BTreeMap<String, FileChange>, text: &str) {
    for line in text.lines() {
        let Some(change) = parse_numstat_line(line) else {
            continue;
        };
        into.entry(change.path.clone())
            .and_modify(|existing| {
                existing.added = existing.added.saturating_add(change.added);
                existing.removed = existing.removed.saturating_add(change.removed);
                existing.binary = existing.binary || change.binary;
            })
            .or_insert(change);
    }
}

/// Parses one `git diff --numstat` line into a [`FileChange`].
pub(super) fn parse_numstat_line(line: &str) -> Option<FileChange> {
    let mut parts = line.splitn(3, '\t');
    let added_raw = parts.next()?;
    let removed_raw = parts.next()?;
    let path = parts.next()?.to_owned();
    if path.is_empty() {
        return None;
    }
    if added_raw == "-" && removed_raw == "-" {
        return Some(FileChange {
            path,
            added: 0,
            removed: 0,
            binary: true,
        });
    }
    let added = added_raw.parse::<u32>().unwrap_or(0);
    let removed = removed_raw.parse::<u32>().unwrap_or(0);
    Some(FileChange {
        path,
        added,
        removed,
        binary: false,
    })
}

/// Adds untracked (`??`) paths from porcelain status as file changes with line counts.
pub(super) async fn add_untracked(
    into: &mut BTreeMap<String, FileChange>,
    worktree: &Path,
) -> AppResult<()> {
    add_untracked_with_env(into, worktree, &[]).await
}

/// Like [`add_untracked`] with extra git env (e.g. `GIT_INDEX_FILE`).
pub(super) async fn add_untracked_with_env(
    into: &mut BTreeMap<String, FileChange>,
    worktree: &Path,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<()> {
    let status = git_with_env(
        worktree,
        &["status", "--porcelain", "--untracked-files=all"],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    for line in status.lines() {
        if !line.starts_with("?? ") {
            continue;
        }
        let path = line[3..].trim().trim_end_matches('/').to_owned();
        if path.is_empty() || into.contains_key(&path) {
            continue;
        }
        into.insert(path.clone(), untracked_change(worktree, path).await);
    }
    Ok(())
}

/// Counts lines for one untracked path, or marks it binary.
async fn untracked_change(worktree: &Path, path: String) -> FileChange {
    let full = worktree.join(&path);
    let Ok(meta) = tokio::fs::metadata(&full).await else {
        return zero_change(path, false);
    };
    if !meta.is_file() {
        return zero_change(path, false);
    }
    if meta.len() > UNTRACKED_READ_CAP {
        return zero_change(path, true);
    }
    let Ok(bytes) = tokio::fs::read(&full).await else {
        return zero_change(path, false);
    };
    if bytes.iter().take(BINARY_PROBE).any(|byte| *byte == 0) {
        return zero_change(path, true);
    }
    FileChange {
        added: count_lines(&bytes),
        removed: 0,
        binary: false,
        path,
    }
}

fn zero_change(path: String, binary: bool) -> FileChange {
    FileChange {
        path,
        added: 0,
        removed: 0,
        binary,
    }
}

fn count_lines(bytes: &[u8]) -> u32 {
    if bytes.is_empty() {
        return 0;
    }
    let mut newlines = 0_usize;
    for byte in bytes {
        if *byte == b'\n' {
            newlines = newlines.saturating_add(1);
        }
    }
    let extra = usize::from(bytes.last() != Some(&b'\n'));
    u32::try_from(newlines.saturating_add(extra)).unwrap_or(u32::MAX)
}

/// Sums files / added / removed from numstat text (binary counts as one file, 0/0 lines).
pub(super) fn sum_numstat(text: &str) -> (u32, u32, u32) {
    let mut files = 0_u32;
    let mut added = 0_u32;
    let mut removed = 0_u32;
    for line in text.lines() {
        let Some(change) = parse_numstat_line(line) else {
            continue;
        };
        files = files.saturating_add(1);
        added = added.saturating_add(change.added);
        removed = removed.saturating_add(change.removed);
    }
    (files, added, removed)
}

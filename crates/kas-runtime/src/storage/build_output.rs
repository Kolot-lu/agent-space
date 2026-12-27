//! Whether a worktree directory is build output that may be removed.

use crate::git::cmd::git_with_env;
use std::path::Path;

/// Ignored by git, holding no tracked file and no `.env` file at its top. Errors count as `false`.
pub(super) async fn is_build_output(worktree: &Path, dir: &Path) -> bool {
    let Ok(relative) = dir.strip_prefix(worktree) else {
        return false;
    };
    let Some(relative) = relative.to_str().filter(|path| !path.is_empty()) else {
        return false;
    };
    if !is_reached_without_links(worktree, dir) || holds_env_file(dir) {
        return false;
    }
    let ignored = git_with_env(worktree, &["check-ignore", "--quiet", "--", relative], &[])
        .await
        .is_ok();
    ignored
        && git_with_env(worktree, &["ls-files", "--", relative], &[])
            .await
            .is_ok_and(|tracked| tracked.trim().is_empty())
}

/// `dir` and every directory between it and the worktree are real directories.
fn is_reached_without_links(worktree: &Path, dir: &Path) -> bool {
    dir.ancestors()
        .take_while(|path| *path != worktree)
        .all(|path| std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir()))
}

fn holds_env_file(dir: &Path) -> bool {
    std::fs::read_dir(dir).map_or(true, |entries| {
        entries
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().starts_with(".env"))
    })
}

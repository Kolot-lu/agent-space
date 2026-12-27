//! Whether a worktree directory is build output that may be removed.
//!
//! A folder name proves nothing: `src/build` or `xtask/src/dist` can be source. Only git can
//! say, and whatever it cannot answer is kept.

use crate::git::cmd::{git_raw, git_with_env};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Folders asked about in one git call, to stay within the command line limit.
const BATCH: usize = 200;

/// Ignored by git, holding no tracked file and no `.env` file at its top. Errors count as `false`.
pub(super) async fn is_build_output(worktree: &Path, dir: &Path) -> bool {
    !build_outputs(worktree, &[dir.to_path_buf()])
        .await
        .is_empty()
}

/// The folders of `dirs` that [`is_build_output`], asking git once for all of them.
pub(super) async fn build_outputs(worktree: &Path, dirs: &[PathBuf]) -> HashSet<PathBuf> {
    // Without its own `.git`, git would answer for whatever repository lies above.
    if std::fs::symlink_metadata(worktree.join(".git")).is_err() {
        return HashSet::new();
    }
    let candidates: Vec<(String, &PathBuf)> = dirs
        .iter()
        .filter_map(|dir| Some((relative(worktree, dir)?, dir)))
        .collect();
    let mut outputs = HashSet::new();
    for batch in candidates.chunks(BATCH) {
        let ignored = ignored(worktree, batch).await;
        if ignored.is_empty() {
            continue;
        }
        let Some(tracked) = tracked(worktree, &ignored).await else {
            continue;
        };
        for (relative, dir) in ignored {
            let prefix = format!("{relative}/");
            if !tracked.iter().any(|file| file.starts_with(&prefix)) {
                outputs.insert((*dir).clone());
            }
        }
    }
    outputs
}

/// `dir` as git names it, when it may be asked about at all.
fn relative(worktree: &Path, dir: &Path) -> Option<String> {
    let relative = dir.strip_prefix(worktree).ok()?.to_str()?;
    let safe = !relative.is_empty() && is_reached_without_links(worktree, dir);
    (safe && !holds_env_file(dir)).then(|| relative.replace('\\', "/"))
}

/// The folders git ignores. A batch git refuses as a whole (a submodule in it, say) is asked
/// about folder by folder.
async fn ignored<'a>(
    worktree: &Path,
    batch: &[(String, &'a PathBuf)],
) -> Vec<(String, &'a PathBuf)> {
    // `./` keeps a name starting with `:` from being read as pathspec magic.
    let paths: Vec<String> = batch.iter().map(|(path, _)| format!("./{path}")).collect();
    let mut args = vec!["-c", "core.quotePath=false", "check-ignore", "--"];
    args.extend(paths.iter().map(String::as_str));
    let Ok(output) = git_raw(worktree, &args, &[]).await else {
        return Vec::new();
    };
    // 1: none of them is ignored.
    if matches!(output.code, Some(0 | 1)) {
        let listed: HashSet<&str> = output.stdout.lines().collect();
        return batch
            .iter()
            .zip(&paths)
            .filter(|(_, path)| listed.contains(path.as_str()))
            .map(|(candidate, _)| candidate.clone())
            .collect();
    }
    let mut found = Vec::new();
    for (candidate, path) in batch.iter().zip(&paths) {
        let args = ["check-ignore", "--quiet", "--", path.as_str()];
        if git_with_env(worktree, &args, &[]).await.is_ok() {
            found.push(candidate.clone());
        }
    }
    found
}

/// Tracked files under any of the folders; `None` when git cannot say.
async fn tracked(worktree: &Path, folders: &[(String, &PathBuf)]) -> Option<Vec<String>> {
    let mut args = vec!["--literal-pathspecs", "ls-files", "-z", "--"];
    args.extend(folders.iter().map(|(path, _)| path.as_str()));
    let files = git_with_env(worktree, &args, &[]).await.ok()?;
    Some(
        files
            .split('\0')
            .filter(|file| !file.is_empty())
            .map(str::to_owned)
            .collect(),
    )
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

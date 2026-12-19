//! Git facts for a worktree, reusing kas-runtime git helpers.

use crate::git::helpers::{current_branch, is_ancestor, porcelain_paths};
use std::path::Path;

/// Dirty / unmerged facts for one worktree. Failures count as dirty+unmerged so the item is kept.
pub(super) async fn worktree_facts(worktree: &Path, default_branch: Option<&str>) -> (bool, bool) {
    let dirty = porcelain_paths(worktree, &[])
        .await
        .map_or(true, |paths| !paths.is_empty());
    let unmerged = is_unmerged(worktree, default_branch).await;
    (dirty, unmerged)
}

async fn is_unmerged(worktree: &Path, default_branch: Option<&str>) -> bool {
    let Ok(branch) = current_branch(worktree, &[]).await else {
        return true;
    };
    if let Some(target) = default_branch.filter(|name| !name.is_empty()) {
        return match is_ancestor(worktree, &branch, target, &[]).await {
            Ok(merged) => !merged,
            Err(_) => true,
        };
    }
    match is_ancestor(worktree, &branch, "@{upstream}", &[]).await {
        Ok(merged) => !merged,
        Err(_) => true,
    }
}

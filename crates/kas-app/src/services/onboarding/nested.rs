//! Each file is reported by the repo that owns it: a repo's findings leave out what lies under
//! another project repo nested in its folder. Nested git folders that are not project repos stay.

use kas_domain::{Repo, RepoFindings, RepoId};
use std::path::{Path, PathBuf};

/// Drops, from every repo's findings, the paths under another project repo inside that repo.
pub(super) fn drop_nested_repos(repos: &[Repo], findings: &mut [(RepoId, RepoFindings)]) {
    for (id, found) in findings.iter_mut() {
        let Some(outer) = repos.iter().find(|repo| repo.id() == *id) else {
            continue;
        };
        let inner = inner_roots(outer, repos);
        if inner.is_empty() {
            continue;
        }
        let owned = |path: &Path| !inner.iter().any(|root| path.starts_with(root));
        found.stack.retain(|item| owned(&item.manifest));
        found.rule_files.retain(|file| owned(&file.path));
        found.env_files.retain(|file| owned(&file.path));
        found.mcp_configs.retain(|config| owned(&config.path));
        found.skills.retain(|skill| owned(&skill.path));
        found.plan_files.retain(|plan| owned(&plan.path));
        found.commands.retain(|command| owned(&command.source));
        found.icons.retain(|icon| owned(&icon.path));
    }
}

/// Roots of the other project repos inside `outer`, relative to `outer`'s root.
fn inner_roots(outer: &Repo, repos: &[Repo]) -> Vec<PathBuf> {
    repos
        .iter()
        .filter(|repo| repo.id() != outer.id())
        .filter_map(|repo| repo.path().strip_prefix(outer.path()).ok())
        .filter(|relative| !relative.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .collect()
}

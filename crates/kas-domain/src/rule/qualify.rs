//! Match rule globs against repo-qualified path text.

use super::RuleGlob;
use crate::{Project, RepoId, parse_repo_path, repo_prefix};

/// Repo limit and relative pattern of a glob. A `name:` prefix limits the glob to that repo.
#[must_use]
pub fn glob_parts<'a>(project: &Project, text: &'a str) -> (Option<RepoId>, &'a str) {
    match repo_prefix(project, text) {
        Some((repo, rest)) => (Some(repo), rest),
        None => (None, text),
    }
}

/// True when `glob` matches `file` in `project`. A plain glob matches in every repo.
#[must_use]
pub fn rule_glob_matches(project: &Project, glob: &RuleGlob, file: &str) -> bool {
    let Ok(parsed) = parse_repo_path(project, file) else {
        return glob.matches(file);
    };
    let (limit, pattern) = glob_parts(project, glob.as_str());
    if limit.is_some_and(|repo| repo != parsed.repo) {
        return false;
    }
    RuleGlob::new(pattern).is_ok_and(|item| item.matches(&parsed.path))
}

/// True when `scope` applies to `target` using repo-qualified glob matching.
#[must_use]
pub fn rule_applies_in(
    project: &Project,
    scope: &super::RuleScope,
    target: &super::RuleTarget,
) -> bool {
    match scope {
        super::RuleScope::Glob(glob) => target
            .files
            .iter()
            .any(|file| rule_glob_matches(project, glob, file)),
        other => super::rule_applies(other, target),
    }
}

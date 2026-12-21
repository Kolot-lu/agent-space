//! Tracked files of every repo in a project, listed as §2 path text.

use super::RulesService;
use crate::AppResult;
use kas_domain::{
    BlobHash, Project, ProjectId, RepoId, RepoPath, RuleGlob, format_repo_path, glob_parts,
    parse_repo_path,
};
use std::path::PathBuf;

/// One repository root and its tracked files.
pub(super) struct RepoTracked {
    pub repo: RepoId,
    pub root: PathBuf,
    pub tracked: Vec<(String, BlobHash)>,
}

impl RulesService {
    /// Tracked files of every repo, or an empty list when the project has no repo.
    pub(super) async fn all_repo_files(
        &self,
        project: ProjectId,
    ) -> AppResult<(Project, Vec<RepoTracked>)> {
        let loaded = crate::services::lookup::load_project(&self.deps, project).await?;
        let mut repos = Vec::new();
        for repo in loaded.repos() {
            let tracked = self.memory.files.tracked(repo.path()).await?;
            repos.push(RepoTracked {
                repo: repo.id(),
                root: repo.path().to_path_buf(),
                tracked,
            });
        }
        Ok((loaded, repos))
    }
}

/// Formats `path` in `repo` with [`format_repo_path`].
pub(super) fn listed_path(project: &Project, repo: RepoId, path: &str) -> String {
    format_repo_path(
        project,
        &RepoPath {
            repo,
            path: path.to_owned(),
        },
    )
}

/// True when `glob` matches any tracked file of the repos it covers.
pub(super) fn glob_hits_tracked(project: &Project, glob: &RuleGlob, repos: &[RepoTracked]) -> bool {
    let (limit, pattern) = glob_parts(project, glob.as_str());
    let Ok(relative) = RuleGlob::new(pattern) else {
        return false;
    };
    repos.iter().any(|repo| {
        if limit.is_some_and(|id| id != repo.repo) {
            return false;
        }
        repo.tracked.iter().any(|(path, _)| relative.matches(path))
    })
}

/// True when `text` is a tracked file of the named repo, or of any repo when unprefixed.
pub(super) fn tracked_has(project: &Project, repos: &[RepoTracked], text: &str) -> bool {
    let Ok(parsed) = parse_repo_path(project, text) else {
        return false;
    };
    let named = kas_domain::repo_prefix(project, text).is_some();
    repos.iter().any(|repo| {
        if named && repo.repo != parsed.repo {
            return false;
        }
        repo.tracked.iter().any(|(path, _)| path == &parsed.path)
    })
}

/// Root and relative path for an import source listed as §2 text.
pub(super) fn source_location<'a>(
    project: &Project,
    repos: &'a [RepoTracked],
    text: &str,
) -> Option<(&'a PathBuf, String)> {
    let parsed = parse_repo_path(project, text).ok()?;
    let repo = repos.iter().find(|item| item.repo == parsed.repo)?;
    Some((&repo.root, parsed.path))
}

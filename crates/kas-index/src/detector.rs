//! [`RepoDetector`] adapter over [`detect_repo`].

use crate::detect::detect_repo;
use kas_app::AppResult;
use kas_app::ports::RepoDetector;
use kas_domain::RepoFindings;
use std::path::Path;

/// Runs the deterministic onboarding scan for a repository root.
#[derive(Debug, Default, Clone, Copy)]
pub struct IndexRepoDetector;

impl RepoDetector for IndexRepoDetector {
    fn detect(&self, root: &Path) -> AppResult<RepoFindings> {
        detect_repo(root).map_err(Into::into)
    }
}

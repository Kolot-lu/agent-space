//! Scripted [`RepoDetector`] fake.

use crate::ports::RepoDetector;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::RepoFindings;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Returns canned onboarding findings per repository root.
#[derive(Default)]
pub struct FakeRepoDetector {
    scripts: Mutex<HashMap<PathBuf, RepoFindings>>,
}

impl FakeRepoDetector {
    /// Empty detector.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Scripts the findings returned for `root`.
    pub fn insert(&self, root: PathBuf, findings: RepoFindings) {
        lock(&self.scripts).insert(root, findings);
    }
}

impl RepoDetector for FakeRepoDetector {
    fn detect(&self, root: &Path) -> AppResult<RepoFindings> {
        lock(&self.scripts)
            .get(root)
            .cloned()
            .ok_or_else(|| AppError::NotFound {
                entity: "repo findings",
                id: root.display().to_string(),
            })
    }
}

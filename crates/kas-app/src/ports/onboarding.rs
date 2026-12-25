//! Ports for repository onboarding detection and stored findings.

use crate::AppResult;
use kas_domain::{ChangesetId, ProjectId, RepoFindings, RepoId};
use std::path::Path;
use time::OffsetDateTime;

/// When one onboarding run stored its findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnboardingRun {
    /// Changeset of that run.
    pub changeset: ChangesetId,
    /// Time the findings were saved.
    pub at: OffsetDateTime,
}

/// Synchronous repository scan. Callers run it on `spawn_blocking`.
pub trait RepoDetector: Send + Sync {
    /// Scans `root` and returns deterministic findings.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when the root is not a directory or a read fails.
    fn detect(&self, root: &Path) -> AppResult<RepoFindings>;
}

/// Persistence for the findings of one onboarding changeset.
#[async_trait::async_trait]
pub trait OnboardingRepo: Send + Sync {
    /// Replaces the findings stored for `changeset`, saved at `at`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(
        &self,
        changeset: ChangesetId,
        project: ProjectId,
        at: OffsetDateTime,
        findings: &[(RepoId, RepoFindings)],
    ) -> AppResult<()>;

    /// Loads findings for `changeset`; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, changeset: ChangesetId) -> AppResult<Option<Vec<(RepoId, RepoFindings)>>>;

    /// Newest run of `project` (latest `at`), or `None` when onboarding never ran.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn latest(&self, project: ProjectId) -> AppResult<Option<OnboardingRun>>;
}

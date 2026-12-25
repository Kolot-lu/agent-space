//! In-memory [`OnboardingRepo`].

use crate::AppResult;
use crate::ports::{OnboardingRepo, OnboardingRun};
use crate::testing::util::lock;
use kas_domain::{ChangesetId, ProjectId, RepoFindings, RepoId};
use std::collections::HashMap;
use std::sync::Mutex;
use time::OffsetDateTime;

type StoredFindings = (ProjectId, OffsetDateTime, Vec<(RepoId, RepoFindings)>);

/// In-memory onboarding findings store.
#[derive(Default)]
pub struct FakeOnboardingRepo {
    rows: Mutex<HashMap<ChangesetId, StoredFindings>>,
}

impl FakeOnboardingRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops every findings row of `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.rows).retain(|_, (owner, _, _)| *owner != project);
    }

    /// Drops the findings row of `changeset`.
    pub fn delete_by_changeset(&self, changeset: ChangesetId) {
        lock(&self.rows).remove(&changeset);
    }
}

#[async_trait::async_trait]
impl OnboardingRepo for FakeOnboardingRepo {
    async fn save(
        &self,
        changeset: ChangesetId,
        project: ProjectId,
        at: OffsetDateTime,
        findings: &[(RepoId, RepoFindings)],
    ) -> AppResult<()> {
        lock(&self.rows).insert(changeset, (project, at, findings.to_vec()));
        Ok(())
    }

    async fn get(&self, changeset: ChangesetId) -> AppResult<Option<Vec<(RepoId, RepoFindings)>>> {
        Ok(lock(&self.rows)
            .get(&changeset)
            .map(|(_, _, findings)| findings.clone()))
    }

    async fn latest(&self, project: ProjectId) -> AppResult<Option<OnboardingRun>> {
        Ok(lock(&self.rows)
            .iter()
            .filter(|(_, (owner, _, _))| *owner == project)
            .max_by_key(|(id, (_, at, _))| (*at, **id))
            .map(|(id, (_, at, _))| OnboardingRun {
                changeset: *id,
                at: *at,
            }))
    }
}

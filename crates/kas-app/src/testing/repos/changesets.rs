//! In-memory [`ChangesetRepo`].

use crate::AppResult;
use crate::ports::ChangesetRepo;
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{Changeset, ChangesetId, ProjectId};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory changeset store.
#[derive(Default)]
pub struct FakeChangesetRepo {
    rows: Mutex<HashMap<ChangesetId, Changeset>>,
}

impl FakeChangesetRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops every changeset of `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.rows).retain(|_, changeset| changeset.project() != project);
    }
}

#[async_trait::async_trait]
impl ChangesetRepo for FakeChangesetRepo {
    async fn save(&self, changeset: &Changeset) -> AppResult<()> {
        lock(&self.rows).insert(changeset.id(), changeset.clone());
        Ok(())
    }

    async fn get(&self, id: ChangesetId) -> AppResult<Option<Changeset>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn list_by_project(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> AppResult<Vec<Changeset>> {
        let mut items: Vec<Changeset> = lock(&self.rows)
            .values()
            .filter(|changeset| changeset.project() == project)
            .filter(|changeset| !open_only || changeset.open())
            .cloned()
            .collect();
        sort_by_created_then_id(&mut items, Changeset::created_at, Changeset::id);
        items.reverse();
        items.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(items)
    }
}

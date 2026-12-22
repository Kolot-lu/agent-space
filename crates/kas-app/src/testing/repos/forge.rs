//! In-memory [`ForgeLinkRepo`].

use crate::ports::ForgeLinkRepo;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{ForgeLink, ForgeLinkId, ForgeLinkKind, ProjectId, RepoId, TaskId};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory forge-link store.
#[derive(Default)]
pub struct FakeForgeLinkRepo {
    rows: Mutex<HashMap<ForgeLinkId, ForgeLink>>,
}

impl FakeForgeLinkRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn put(&self, link: &ForgeLink, must_exist: bool) -> AppResult<()> {
        let mut rows = lock(&self.rows);
        let exists = rows.contains_key(&link.id());
        if must_exist && !exists {
            return Err(AppError::NotFound {
                entity: "forge_link",
                id: link.id().to_string(),
            });
        }
        if !must_exist && exists {
            return Err(AppError::AlreadyExists {
                entity: "forge_link",
                id: link.id().to_string(),
            });
        }
        rows.insert(link.id(), link.clone());
        Ok(())
    }

    fn sorted(links: impl Iterator<Item = ForgeLink>) -> Vec<ForgeLink> {
        let mut rows: Vec<ForgeLink> = links.collect();
        rows.sort_by_key(|link| (link.synced_at(), link.id()));
        rows
    }
}

#[async_trait::async_trait]
impl ForgeLinkRepo for FakeForgeLinkRepo {
    async fn insert(&self, link: &ForgeLink) -> AppResult<()> {
        self.put(link, false)
    }

    async fn update(&self, link: &ForgeLink) -> AppResult<()> {
        self.put(link, true)
    }

    async fn get(&self, id: ForgeLinkId) -> AppResult<Option<ForgeLink>> {
        Ok(lock(&self.rows).get(&id).cloned())
    }

    async fn list_project(&self, project: ProjectId) -> AppResult<Vec<ForgeLink>> {
        let rows = lock(&self.rows);
        let mine = rows.values().filter(|link| link.project() == project);
        Ok(Self::sorted(mine.cloned()))
    }

    async fn list_task(&self, task: TaskId) -> AppResult<Vec<ForgeLink>> {
        Ok(Self::sorted(
            lock(&self.rows)
                .values()
                .filter(|link| link.task() == task)
                .cloned(),
        ))
    }

    async fn find_issue(
        &self,
        project: ProjectId,
        repo: RepoId,
        number: u64,
    ) -> AppResult<Option<ForgeLink>> {
        Ok(lock(&self.rows)
            .values()
            .find(|link| {
                link.project() == project
                    && link.repo() == repo
                    && link.number() == number
                    && matches!(link.kind(), ForgeLinkKind::Issue)
            })
            .cloned())
    }
}

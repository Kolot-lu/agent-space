//! In-memory [`ProjectRepo`].

use super::agent::InMemoryAgentRepo;
use super::message::InMemoryMessageRepo;
use super::onboarding::FakeOnboardingRepo;
use super::permission::InMemoryPermissionRepo;
use super::table::{Table, not_found};
use super::task::InMemoryTaskRepo;
use super::tooling::FakeToolingRepo;
use super::usage::FakeUsageRepo;
use crate::AppResult;
use crate::ports::ProjectRepo;
use crate::testing::event_log::InMemoryEventLog;
use crate::testing::util::{lock, sort_by_created_then_id};
use kas_domain::{Project, ProjectId};
use std::sync::{Arc, Mutex, OnceLock};

/// Sibling in-memory stores used by [`ProjectRepo::delete_data`].
#[derive(Clone)]
pub struct InMemoryProjectDataLinks {
    /// Agent rows.
    pub agents: Arc<InMemoryAgentRepo>,
    /// Task rows.
    pub tasks: Arc<InMemoryTaskRepo>,
    /// Mailbox rows.
    pub messages: Arc<InMemoryMessageRepo>,
    /// Permission-request rows.
    pub permissions: Arc<InMemoryPermissionRepo>,
    /// Per-agent event timelines.
    pub event_log: Arc<InMemoryEventLog>,
    /// Onboarding findings rows.
    pub onboarding: Arc<FakeOnboardingRepo>,
    /// MCP servers, skills and task skill attachments.
    pub tooling: Arc<FakeToolingRepo>,
    /// Token usage ledger and budgets.
    pub usage: Option<Arc<FakeUsageRepo>>,
    /// Task-review rows.
    pub reviews: Option<Arc<super::FakeReviewRepo>>,
}

impl InMemoryProjectDataLinks {
    /// Empty sibling stores, optionally sharing task, onboarding and tooling fakes.
    #[must_use]
    pub fn fresh(
        tasks: Arc<InMemoryTaskRepo>,
        onboarding: Arc<FakeOnboardingRepo>,
        tooling: Arc<FakeToolingRepo>,
    ) -> Self {
        Self {
            agents: Arc::new(InMemoryAgentRepo::new()),
            tasks,
            messages: Arc::new(InMemoryMessageRepo::new()),
            permissions: Arc::new(InMemoryPermissionRepo::new()),
            event_log: Arc::new(InMemoryEventLog::new()),
            onboarding,
            tooling,
            usage: None,
            reviews: None,
        }
    }
}

/// In-memory [`ProjectRepo`].
#[derive(Default)]
pub struct InMemoryProjectRepo {
    table: Mutex<Table<ProjectId, Project>>,
    data: OnceLock<InMemoryProjectDataLinks>,
}

impl InMemoryProjectRepo {
    /// Empty project store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Wires sibling stores so [`ProjectRepo::delete_data`] can clear related rows.
    ///
    /// # Panics
    /// Panics when called more than once.
    #[allow(clippy::panic)]
    pub fn attach_data(&self, links: InMemoryProjectDataLinks) {
        assert!(
            self.data.set(links).is_ok(),
            "project data links already attached"
        );
    }
}

#[async_trait::async_trait]
impl ProjectRepo for InMemoryProjectRepo {
    async fn get(&self, id: ProjectId) -> AppResult<Option<Project>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn list(&self) -> AppResult<Vec<Project>> {
        let table = lock(&self.table);
        let mut projects: Vec<Project> = table.values().cloned().collect();
        sort_by_created_then_id(&mut projects, Project::created_at, Project::id);
        Ok(projects)
    }

    async fn save(&self, project: &Project) -> AppResult<()> {
        lock(&self.table).upsert(project.id(), project.clone());
        Ok(())
    }

    async fn delete(&self, id: ProjectId) -> AppResult<()> {
        lock(&self.table)
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| not_found("project", &id))
    }

    async fn delete_data(&self, id: ProjectId) -> AppResult<()> {
        if lock(&self.table).get(&id).is_none() {
            return Err(not_found("project", &id));
        }
        if let Some(links) = self.data.get() {
            let agent_ids = links.agents.ids_by_project(id);
            links.event_log.delete_agents(&agent_ids);
            links.permissions.delete_for_agents(&agent_ids);
            links.agents.delete_by_project(id);
            let task_ids = links.tasks.ids_by_project(id);
            links.tasks.delete_by_project(id);
            links.messages.delete_by_project(id);
            links.onboarding.delete_by_project(id);
            links.tooling.delete_tasks(&task_ids);
            links.tooling.delete_by_project(id);
            if let Some(usage) = &links.usage {
                usage.delete_by_project(id);
            }
            if let Some(reviews) = &links.reviews {
                reviews.delete_by_project(id);
            }
        }
        lock(&self.table)
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| not_found("project", &id))
    }
}

//! In-memory [`AgentRepo`].

use super::table::{Table, not_found};
use crate::ports::{AgentChange, AgentRepo};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{Agent, AgentId, AgentName, ProjectId};
use std::sync::Mutex;

/// In-memory [`AgentRepo`].
#[derive(Default)]
pub struct InMemoryAgentRepo {
    table: Mutex<Table<AgentId, Agent>>,
}

impl InMemoryAgentRepo {
    /// Empty agent store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Agent ids belonging to `project`.
    #[must_use]
    pub fn ids_by_project(&self, project: ProjectId) -> Vec<AgentId> {
        lock(&self.table)
            .values()
            .filter(|agent| agent.project_id() == project)
            .map(Agent::id)
            .collect()
    }

    /// Removes every agent for `project`.
    pub fn delete_by_project(&self, project: ProjectId) {
        let mut table = lock(&self.table);
        let ids: Vec<AgentId> = table
            .values()
            .filter(|agent| agent.project_id() == project)
            .map(Agent::id)
            .collect();
        for id in ids {
            table.remove(&id);
        }
    }
}

#[async_trait::async_trait]
impl AgentRepo for InMemoryAgentRepo {
    async fn get(&self, id: AgentId) -> AppResult<Option<Agent>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>> {
        let mut agents = self.list_all_by_project(project).await?;
        agents.retain(|agent| !agent.is_removed());
        Ok(agents)
    }

    async fn list_all_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>> {
        let table = lock(&self.table);
        let mut agents: Vec<Agent> = table
            .values()
            .filter(|agent| agent.project_id() == project)
            .cloned()
            .collect();
        agents.sort_by(|left, right| left.name().cmp(right.name()));
        Ok(agents)
    }

    async fn find_by_name(&self, project: ProjectId, name: &AgentName) -> AppResult<Option<Agent>> {
        Ok(lock(&self.table)
            .values()
            .find(|agent| {
                agent.project_id() == project && agent.name() == name && !agent.is_removed()
            })
            .cloned())
    }

    async fn save(&self, agent: &Agent) -> AppResult<()> {
        write(&mut lock(&self.table), agent)
    }

    async fn update(&self, id: AgentId, change: AgentChange) -> AppResult<Agent> {
        let mut table = lock(&self.table);
        let mut agent = table.get(&id).ok_or_else(|| not_found("agent", &id))?;
        change(&mut agent)?;
        write(&mut table, &agent)?;
        Ok(agent)
    }

    async fn delete(&self, id: AgentId) -> AppResult<()> {
        lock(&self.table)
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| not_found("agent", &id))
    }
}

fn write(table: &mut Table<AgentId, Agent>, agent: &Agent) -> AppResult<()> {
    if let Some(existing) = table.values().find(|other| {
        !agent.is_removed()
            && !other.is_removed()
            && other.project_id() == agent.project_id()
            && other.name() == agent.name()
            && other.id() != agent.id()
    }) {
        return Err(AppError::AlreadyExists {
            entity: "agent",
            id: existing.id().to_string(),
        });
    }
    table.upsert(agent.id(), agent.clone());
    Ok(())
}

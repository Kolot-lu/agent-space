//! [`AgentRoots`] over the stored agents and the live session pids.

use crate::ports::{AgentRoot, AgentRoots};
use crate::services::AgentService;
use crate::{AppResult, Deps};
use kas_domain::Agent;
use std::path::PathBuf;
use std::sync::Arc;

/// Roots from agent workspaces and the pids of live provider sessions.
pub struct AgentRootsFromAgents {
    deps: Deps,
    agents: Arc<AgentService>,
}

impl AgentRootsFromAgents {
    /// Builds the adapter.
    #[must_use]
    pub fn new(deps: Deps, agents: Arc<AgentService>) -> Self {
        Self { deps, agents }
    }
}

#[async_trait::async_trait]
impl AgentRoots for AgentRootsFromAgents {
    async fn roots(&self) -> AppResult<Vec<AgentRoot>> {
        let pids = self.agents.session_pids();
        let mut roots = Vec::new();
        for project in self.deps.projects.list().await? {
            for agent in self.deps.agents.list_by_project(project.id()).await? {
                roots.push(AgentRoot {
                    agent: agent.id(),
                    pids: pids.get(&agent.id()).copied().into_iter().collect(),
                    dirs: dirs_of(&agent),
                });
            }
        }
        Ok(roots)
    }
}

fn dirs_of(agent: &Agent) -> Vec<PathBuf> {
    let Some(workspace) = agent.workspace() else {
        return Vec::new();
    };
    let mut dirs = vec![workspace.cwd().to_path_buf()];
    dirs.extend(workspace.checkouts().into_iter().map(|item| item.path));
    dirs.sort();
    dirs.dedup();
    dirs
}

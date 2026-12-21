//! Fills [`LaunchSpec::extra_mcp`] from project MCP servers at agent launch.

use super::AgentService;
use crate::ports::LaunchSpec;
use crate::{AppResult, ProjectScope};
use kas_domain::Agent;

impl AgentService {
    pub(super) async fn fill_extra_mcp(
        &self,
        spec: &mut LaunchSpec,
        agent: &Agent,
    ) -> AppResult<()> {
        let Some(tooling) = self.tooling() else {
            return Ok(());
        };
        let loaded = tooling
            .servers_for_launch(
                ProjectScope::Project(agent.project_id()),
                agent.project_id(),
                agent.role(),
            )
            .await?;
        if !loaded.skipped.is_empty() {
            let names: Vec<&str> = loaded
                .skipped
                .iter()
                .map(|(name, _)| name.as_str())
                .collect();
            tracing::warn!(servers = ?names, "skipped MCP servers at launch");
        }
        spec.extra_mcp = loaded.servers;
        Ok(())
    }
}

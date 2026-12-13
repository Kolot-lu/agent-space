//! In-memory [`McpAccess`] double recording issue/revoke calls.

use crate::AppResult;
use crate::ports::{McpAccess, McpEndpoint, McpToolset};
use crate::testing::util::lock;
use kas_domain::{AgentId, ProjectId};
use std::sync::Mutex;

/// One recorded [`McpAccess::issue`] call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssuedCredential {
    /// Agent credentials were issued for.
    pub agent: AgentId,
    /// Project the agent belongs to.
    pub project: ProjectId,
    /// Toolset issued.
    pub toolset: McpToolset,
}

/// Records `issue`/`revoke` calls; always succeeds with a deterministic fake endpoint.
#[derive(Default)]
pub struct FakeMcpAccess {
    issued: Mutex<Vec<IssuedCredential>>,
    revoked: Mutex<Vec<AgentId>>,
}

impl FakeMcpAccess {
    /// Creates an empty double.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Every `issue` call so far, oldest first.
    #[must_use]
    pub fn issued(&self) -> Vec<IssuedCredential> {
        lock(&self.issued).clone()
    }

    /// Every agent `revoke` was called for, oldest first.
    #[must_use]
    pub fn revoked(&self) -> Vec<AgentId> {
        lock(&self.revoked).clone()
    }
}

impl McpAccess for FakeMcpAccess {
    fn issue(
        &self,
        agent: AgentId,
        project: ProjectId,
        toolset: McpToolset,
    ) -> AppResult<McpEndpoint> {
        lock(&self.issued).push(IssuedCredential {
            agent,
            project,
            toolset,
        });
        Ok(McpEndpoint {
            url: "http://127.0.0.1:0/mcp".to_owned(),
            bearer_token: format!("fake-mcp-token-{agent}"),
        })
    }

    fn revoke(&self, agent: AgentId) -> AppResult<()> {
        lock(&self.revoked).push(agent);
        Ok(())
    }
}

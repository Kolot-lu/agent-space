//! Per-agent MCP credential issuance/revocation port.

use crate::AppResult;
use crate::ports::McpEndpoint;
use kas_domain::{AgentId, ProjectId};

/// Which MCP toolset a session may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpToolset {
    /// Coordinator tools.
    Coordinator,
    /// Worker tools.
    Worker,
}

/// Issues and revokes per-agent MCP credentials for new sessions.
pub trait McpAccess: Send + Sync {
    /// Issues (or re-issues) credentials for `agent`. The returned endpoint goes into
    /// `LaunchSpec.mcp`.
    ///
    /// # Errors
    /// Returns an application error when the credential store cannot be updated.
    fn issue(
        &self,
        agent: AgentId,
        project: ProjectId,
        toolset: McpToolset,
    ) -> AppResult<McpEndpoint>;

    /// Revokes the agent's credentials (stop / delete). Unknown agent → `Ok`.
    ///
    /// # Errors
    /// Returns an application error when the credential store cannot be updated.
    fn revoke(&self, agent: AgentId) -> AppResult<()>;
}

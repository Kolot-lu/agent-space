//! [`McpAccess`] backed by the live [`TokenRegistry`].

use crate::auth::{McpCaller, TokenRegistry, ToolsetKind, new_token};
use kas_app::{AppError, AppResult, McpAccess, McpEndpoint, McpToolset};
use kas_domain::{AgentId, ProjectId};
use std::sync::Arc;

/// Issues bearer tokens into a [`TokenRegistry`] and points sessions at a fixed base URL.
///
/// `base_url` should be the real bound address of the `/mcp` route (`http://127.0.0.1:<port>/mcp`);
/// see [`crate::McpSurface`] and `kas-daemon::compose` for how the daemon resolves it.
pub struct TokenMcpAccess {
    tokens: Arc<TokenRegistry>,
    base_url: String,
}

impl TokenMcpAccess {
    /// Builds an access port over `tokens`, issuing endpoints at `base_url`.
    #[must_use]
    pub fn new(tokens: Arc<TokenRegistry>, base_url: impl Into<String>) -> Self {
        Self {
            tokens,
            base_url: base_url.into(),
        }
    }
}

impl McpAccess for TokenMcpAccess {
    fn issue(
        &self,
        agent: AgentId,
        project: ProjectId,
        toolset: McpToolset,
    ) -> AppResult<McpEndpoint> {
        let token = new_token().map_err(|err| AppError::Storage(err.to_string()))?;
        let toolset = match toolset {
            McpToolset::Coordinator => ToolsetKind::Coordinator,
            McpToolset::Worker => ToolsetKind::Worker,
        };
        self.tokens
            .insert(
                token.clone(),
                McpCaller {
                    agent_id: agent,
                    project_id: project,
                    toolset,
                },
            )
            .map_err(|err| AppError::Storage(err.to_string()))?;
        Ok(McpEndpoint {
            url: self.base_url.clone(),
            bearer_token: token,
        })
    }

    fn revoke(&self, agent: AgentId) -> AppResult<()> {
        self.tokens
            .remove_agent(agent)
            .map_err(|err| AppError::Storage(err.to_string()))
    }
}

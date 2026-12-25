//! Parameters for starting or resuming an agent session.

use super::agent::{McpEndpoint, ProcessEnv};
use kas_domain::{AgentId, ModelChoice, PermissionMode, SessionId};
use std::path::PathBuf;

/// Parameters required to start or resume an agent session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    /// Agent being launched.
    pub agent_id: AgentId,
    /// Model selection (provider routing uses `model.provider`).
    pub model: ModelChoice,
    /// Permission handling mode for the session.
    pub permission_mode: PermissionMode,
    /// Working directory for the agent process.
    pub cwd: PathBuf,
    /// Existing session id to resume, if any.
    pub resume_session: Option<SessionId>,
    /// Optional MCP endpoint to inject at session start.
    pub mcp: Option<McpEndpoint>,
    /// Replaces the profile executable when set (stored user binary).
    pub binary_override: Option<PathBuf>,
    /// Extra environment for the provider process (API keys, CLI path).
    pub extra_env: ProcessEnv,
    /// Extra MCP servers besides [`super::agent::OWN_MCP_SERVER`]. Values are resolved at launch.
    pub extra_mcp: Vec<crate::ports::LaunchMcpServer>,
    /// Checkouts other than [`Self::cwd`], passed to providers that support extra directories.
    pub extra_dirs: Vec<PathBuf>,
    /// Read-only snapshots of repos the role may only read; passed like [`Self::extra_dirs`].
    pub read_dirs: Vec<PathBuf>,
    /// The user's own checkouts (project root and repos, absolute). Providers deny reads of
    /// `.env*` files under them; see [`kas_domain::EnvReadPolicy`].
    pub protected_env_roots: Vec<PathBuf>,
}

impl LaunchSpec {
    /// A spec with no resume session, MCP endpoint, binary override, extra env, MCP servers,
    /// extra directories or protected `.env` roots.
    #[must_use]
    pub fn new(
        agent_id: AgentId,
        model: ModelChoice,
        permission_mode: PermissionMode,
        cwd: PathBuf,
    ) -> Self {
        Self {
            agent_id,
            model,
            permission_mode,
            cwd,
            resume_session: None,
            mcp: None,
            binary_override: None,
            extra_env: ProcessEnv::new(),
            extra_mcp: Vec::new(),
            extra_dirs: Vec::new(),
            read_dirs: Vec::new(),
            protected_env_roots: Vec::new(),
        }
    }
}

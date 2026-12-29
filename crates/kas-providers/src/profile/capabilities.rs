//! Feature flags for a provider, stored as profile data (not `match`es on provider names).

use crate::limits::LimitDialect;
use kas_app::EnvDenyStyle;
use kas_domain::PermissionMode;

/// Which transport a profile prefers for live sessions.
///
/// Headless is also available as a fallback when [`crate::ProviderProfile::acp_available`] is false.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransportKind {
    /// Agent Client Protocol over stdio (default for Claude/Cursor).
    Acp,
    /// One-shot `-p` + NDJSON stream (fallback).
    Headless,
}

/// Feature flags for a provider, stored as profile data (not `match`es on provider names).
///
/// Independent flags by design; not a state machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ProviderCapabilities {
    /// Whether the agent accepts HTTP/SSE/ACP MCP servers on `session/new`.
    supports_mcp: bool,
    /// Whether the agent uses ACP `terminal/create` (not its own shell tool).
    supports_terminal: bool,
    /// Whether ACP `session/load` works for this agent.
    supports_load: bool,
    /// Mid-turn steering (inject input while a prompt is running), used only when the agent also
    /// advertises it at `initialize`.
    supports_steering: bool,
    /// Whether the agent reliably signals finished context compaction on its ACP wire.
    compaction_signal: bool,
    /// Which limit-message dialect [`crate::limits::classify_error`] should try first.
    limit_dialect: LimitDialect,
    /// Native skills folder inside a worktree, when the provider loads skills from disk.
    skills_dir: Option<&'static str>,
    /// Worktree `.env*` deny style, or `None` when the provider cannot enforce it.
    env_deny: Option<EnvDenyStyle>,
    /// Whether the CLI accepts extra working directories besides cwd.
    extra_dirs: bool,
    /// Whether the launch must tell the CLI to trust the session folder.
    trusts_workspace: bool,
    /// Whether the CLI announces each MCP call with its server in the raw input, and names no
    /// server in the permission request itself.
    announces_mcp_calls: bool,
    /// KAS permission modes this provider can honour. `None` means all three.
    permission_modes: Option<&'static [PermissionMode]>,
}

impl ProviderCapabilities {
    /// All flags false (safe default for unknown providers).
    #[must_use]
    pub const fn none() -> Self {
        Self {
            supports_mcp: false,
            supports_terminal: false,
            supports_load: false,
            supports_steering: false,
            compaction_signal: false,
            limit_dialect: LimitDialect::Generic,
            skills_dir: None,
            env_deny: None,
            extra_dirs: false,
            trusts_workspace: false,
            announces_mcp_calls: false,
            permission_modes: None,
        }
    }

    /// Sets whether MCP servers can be injected on `session/new`.
    #[must_use]
    pub const fn with_mcp(mut self, supports: bool) -> Self {
        self.supports_mcp = supports;
        self
    }

    /// Sets whether ACP `terminal/create` is used.
    #[must_use]
    pub const fn with_terminal(mut self, supports: bool) -> Self {
        self.supports_terminal = supports;
        self
    }

    /// Sets whether ACP `session/load` works.
    #[must_use]
    pub const fn with_load(mut self, supports: bool) -> Self {
        self.supports_load = supports;
        self
    }

    /// Sets mid-turn steering support.
    #[must_use]
    pub const fn with_steering(mut self, supports: bool) -> Self {
        self.supports_steering = supports;
        self
    }

    /// Sets whether finished compactions are signalled on the wire.
    #[must_use]
    pub const fn with_compaction_signal(mut self, signal: bool) -> Self {
        self.compaction_signal = signal;
        self
    }

    /// Sets the limit-error dialect for this provider.
    #[must_use]
    pub const fn with_limit_dialect(mut self, dialect: LimitDialect) -> Self {
        self.limit_dialect = dialect;
        self
    }

    /// Sets the worktree folder this provider reads skills from.
    #[must_use]
    pub const fn with_skills_dir(mut self, dir: Option<&'static str>) -> Self {
        self.skills_dir = dir;
        self
    }

    /// Sets how this provider denies `.env*` reads in a worktree.
    #[must_use]
    pub const fn with_env_deny(mut self, style: Option<EnvDenyStyle>) -> Self {
        self.env_deny = style;
        self
    }

    /// Sets whether the CLI announces MCP calls (see [`Self::announces_mcp_calls`]).
    #[must_use]
    pub const fn with_announced_mcp_calls(mut self, announces: bool) -> Self {
        self.announces_mcp_calls = announces;
        self
    }

    /// Whether the server of an MCP call is read from its announcement.
    #[must_use]
    pub const fn announces_mcp_calls(&self) -> bool {
        self.announces_mcp_calls
    }

    /// Sets whether this provider's CLI accepts extra directories besides cwd.
    #[must_use]
    pub const fn with_extra_dirs(mut self, extra_dirs: bool) -> Self {
        self.extra_dirs = extra_dirs;
        self
    }

    /// Sets whether the CLI refuses a session in a folder it does not trust until it is told to
    /// trust the workspace on launch (see [`Self::trusts_workspace`]).
    #[must_use]
    pub const fn with_trusts_workspace(mut self, trusts_workspace: bool) -> Self {
        self.trusts_workspace = trusts_workspace;
        self
    }

    /// Whether the launch passes `--trust --workspace <cwd>` before the subcommand, so a session
    /// in the process folder, and no wider folder, is trusted.
    #[must_use]
    pub const fn trusts_workspace(&self) -> bool {
        self.trusts_workspace
    }

    /// Restricts which KAS [`PermissionMode`] values may be used at spawn.
    ///
    /// `None` (default) means [`PermissionMode::Manual`], [`PermissionMode::AcceptEdits`],
    /// and [`PermissionMode::Auto`] are all supported.
    #[must_use]
    pub const fn with_permission_modes(mut self, modes: Option<&'static [PermissionMode]>) -> Self {
        self.permission_modes = modes;
        self
    }

    /// Whether MCP servers can be injected on `session/new`.
    #[must_use]
    pub const fn supports_mcp(&self) -> bool {
        self.supports_mcp
    }

    /// Whether the agent uses ACP `terminal/create`.
    #[must_use]
    pub const fn supports_terminal(&self) -> bool {
        self.supports_terminal
    }

    /// Whether ACP `session/load` works for this agent.
    #[must_use]
    pub const fn supports_load(&self) -> bool {
        self.supports_load
    }

    /// Whether mid-turn steering is supported.
    #[must_use]
    pub const fn supports_steering(&self) -> bool {
        self.supports_steering
    }

    /// Whether a finished context compaction is signalled (state block after compaction).
    #[must_use]
    pub const fn compaction_signal(&self) -> bool {
        self.compaction_signal
    }

    /// Limit-message dialect for classifying provider errors.
    #[must_use]
    pub const fn limit_dialect(&self) -> LimitDialect {
        self.limit_dialect
    }

    /// Native skills folder, or `None` when the provider has none.
    #[must_use]
    pub const fn skills_dir(&self) -> Option<&'static str> {
        self.skills_dir
    }

    /// Worktree `.env*` deny style, or `None` when the provider cannot enforce it.
    #[must_use]
    pub const fn env_deny(&self) -> Option<EnvDenyStyle> {
        self.env_deny
    }

    /// Whether the CLI accepts extra working directories besides cwd.
    #[must_use]
    pub const fn extra_dirs(&self) -> bool {
        self.extra_dirs
    }

    /// Supported KAS permission modes, or `None` when all modes are supported.
    #[must_use]
    pub const fn permission_modes(&self) -> Option<&'static [PermissionMode]> {
        self.permission_modes
    }

    /// Whether `mode` may be used when spawning this provider.
    #[must_use]
    pub fn supports_permission_mode(&self, mode: PermissionMode) -> bool {
        match self.permission_modes {
            None => true,
            Some(modes) => modes.contains(&mode),
        }
    }
}

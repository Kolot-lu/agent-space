//! Agent provider connector and live session ports.

pub use super::launch_spec::LaunchSpec;
use super::prompt_input::{PromptInput, SteerOutcome};
use crate::AppResult;
use kas_domain::{
    AccountUsage, AgentEventKind, AttachmentId, AttachmentKind, ModelId, PermissionMode,
    PermissionOption, PermissionRequestId, ProviderId, ReasoningEffort, SessionId,
};
use std::collections::BTreeMap;
use std::fmt::{Debug, Formatter};
use std::path::PathBuf;
use std::sync::Arc;

/// MCP HTTP endpoint credentials passed into a new session.
#[derive(Clone, PartialEq, Eq)]
pub struct McpEndpoint {
    /// Base URL of the MCP server.
    pub url: String,
    /// Bearer token presented to the MCP server (never logged).
    pub bearer_token: String,
}

impl Debug for McpEndpoint {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpEndpoint")
            .field("url", &self.url)
            .field("bearer_token", &"***")
            .finish()
    }
}

/// Environment variables added to a provider process.
///
/// `Debug` lists keys only. Values are redacted because they may be secrets.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct ProcessEnv {
    values: BTreeMap<String, String>,
}

impl ProcessEnv {
    /// Empty environment.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces one variable.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values.insert(key.into(), value.into());
    }

    /// Returns the value for `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// Iterates key/value pairs in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.values
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }
}

impl Debug for ProcessEnv {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ProcessEnv(")?;
        formatter.write_str(&self.values.keys().cloned().collect::<Vec<_>>().join(","))?;
        formatter.write_str("=***)")
    }
}

/// One attachment delivered with a prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptAttachment {
    /// Attachment id.
    pub id: AttachmentId,
    /// Original file name.
    pub name: String,
    /// Media type.
    pub mime: String,
    /// Delivery kind derived from [`Self::mime`].
    pub kind: AttachmentKind,
    /// Size in bytes.
    pub size: u64,
    /// Absolute path of the stored file.
    pub path: PathBuf,
}

/// Permission prompt raised by a running agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionPrompt {
    /// Short tool title.
    pub tool_title: String,
    /// Longer description of the requested action.
    pub description: String,
    /// Selectable options offered to the answerer.
    pub options: Vec<PermissionOption>,
    /// MCP server name when the tool is from an MCP server (for example `"kas"`), parsed from the
    /// structured tool identity — never from the display title.
    pub mcp_server: Option<String>,
    /// Paths the tool call touches (ACP `locations`); empty when the provider gave none.
    pub paths: Vec<PathBuf>,
}

/// MCP server name under which Kolot Agent Space exposes its own tools to agents.
pub const OWN_MCP_SERVER: &str = "kas";

impl PermissionPrompt {
    /// Whether the prompt is for one of Kolot Agent Space's own MCP tools (structured identity
    /// only, never the display title). Those are always allowed.
    #[must_use]
    pub fn is_own_mcp_tool(&self) -> bool {
        self.mcp_server.as_deref() == Some(OWN_MCP_SERVER)
    }
}

/// Whether a known provider can be used yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderAvailability {
    /// Installed support: can be checked, configured and launched.
    Available,
    /// Listed for users but not supported yet ("coming soon").
    Planned,
}

/// A provider the daemon can start sessions with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderInfo {
    /// Provider id.
    pub id: ProviderId,
    /// Human-readable name for UI lists.
    pub display_name: String,
    /// Whether sessions accept an MCP endpoint (required for the coordinator).
    pub supports_mcp: bool,
    /// Whether this provider can be used yet.
    pub availability: ProviderAvailability,
    /// Native skills folder inside a worktree, when the provider loads skills from disk.
    pub skills_dir: Option<String>,
    /// Worktree `.env*` deny style, or `None` when the provider cannot enforce it.
    pub env_deny: Option<super::env_guard::EnvDenyStyle>,
}

/// One selectable model of a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelOption {
    /// Model id within the provider.
    pub id: ModelId,
    /// Human-readable label; `None` means the UI should show [`Self::id`].
    pub display_name: Option<String>,
    /// Reasoning efforts this model accepts; empty when the model has none.
    pub reasoning_efforts: Vec<ReasoningEffort>,
}

/// Health snapshot for a single provider installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderHealth {
    /// Provider being checked.
    pub provider: ProviderId,
    /// Whether the CLI binary is installed.
    pub installed: bool,
    /// Reported version string, if available.
    pub version: Option<String>,
    /// Login status when the provider reports it.
    pub logged_in: Option<bool>,
    /// Human-readable problems found during the check.
    pub problems: Vec<String>,
    /// Optional hint for fixing the problems.
    pub fix_hint: Option<String>,
}

/// Receives everything a running session produces. Implemented by the application, called by providers.
#[async_trait::async_trait]
pub trait EventSink: Send + Sync {
    /// Records an agent timeline event.
    async fn emit(&self, kind: AgentEventKind);

    /// Registers a permission request the agent raised under `id`.
    ///
    /// The provider allocates `id` and starts waiting on it before calling this, so a decision
    /// made right away (for example by the permission policy) and delivered through
    /// `AgentSession::answer_permission` always finds its waiter.
    ///
    /// # Errors
    /// Returns an error when the request could not be recorded; the provider then cancels it.
    async fn request_permission(
        &self,
        id: PermissionRequestId,
        prompt: PermissionPrompt,
    ) -> AppResult<()>;

    /// Records a non-empty account-usage snapshot. Default: ignore.
    async fn account_usage(&self, usage: AccountUsage) {
        let _ = usage;
    }
}

/// Starts agent sessions for any registered provider (routing by `spec.model.provider` is the
/// implementation's job).
#[async_trait::async_trait]
pub trait AgentConnector: Send + Sync {
    /// Spawns and initializes a session, wiring events into `sink`.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Provider`] when launch or handshake fails.
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>>;

    /// Checks whether a provider is installed, logged in and usable.
    async fn check(&self, provider: &ProviderId) -> ProviderHealth;

    /// Whether `provider` accepts an MCP endpoint on session start.
    ///
    /// The project coordinator requires this; [`crate::services::CoordinatorService`] rejects
    /// spawning one on a provider that answers `false`. Defaults to `false` (safe for unknown
    /// providers); override from real capability data.
    fn supports_mcp(&self, _provider: &ProviderId) -> bool {
        false
    }

    /// Whether `provider` reliably signals context compaction with
    /// [`kas_domain::AgentEventKind::Compacted`]. Defaults to `false` (resume-only state blocks).
    fn compaction_signal(&self, _provider: &ProviderId) -> bool {
        false
    }

    /// Whether `start` with `LaunchSpec::resume_session = Some(id)` can reload the provider
    /// session `id` (history kept). Defaults to `false`: the app then starts a fresh session.
    fn supports_resume(&self, _provider: &ProviderId) -> bool {
        false
    }

    /// Known providers in catalog display order (planned ones included).
    fn providers(&self) -> Vec<ProviderInfo>;

    /// Model catalog of `provider` (discovered if cached, else the profile fallback).
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] (entity `"provider"`) when the provider is not registered.
    fn models(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>>;
}

/// A live agent session (methods take `&self`; the turn runs in the background).
#[async_trait::async_trait]
pub trait AgentSession: Send + Sync {
    /// Provider session identifier.
    fn session_id(&self) -> SessionId;

    /// Pid of the provider process behind this session, when it has one.
    ///
    /// Fakes and sessions that are not started yet return `None`. Used to attribute listening
    /// sockets to an agent; the process group is not changed by this.
    fn process_id(&self) -> Option<u32>;

    /// Sends a prompt; returns once accepted. Turn progress and `TurnFinished` arrive via the sink.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Provider`] when the prompt is rejected.
    async fn prompt(&self, input: PromptInput) -> AppResult<()>;

    /// Cancels the current turn and keeps the session (pause).
    ///
    /// # Errors
    /// Returns [`crate::AppError::Provider`] when cancel fails.
    async fn cancel(&self) -> AppResult<()>;

    /// Delivers a permission decision for a previously requested id.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Provider`] or [`crate::AppError::NotFound`] on failure.
    async fn answer_permission(
        &self,
        request: PermissionRequestId,
        option_id: &str,
    ) -> AppResult<()>;

    /// Ends the session and its process; the session id stays valid for a later resume.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Provider`] or [`crate::AppError::Runtime`] on failure.
    async fn close(&self) -> AppResult<()>;

    /// Switches the live session's permission mode (provider-side), so the agent asks or acts on its own.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Provider`] when the provider rejects the change.
    async fn set_permission_mode(&self, mode: PermissionMode) -> AppResult<()>;

    /// Switches the live session's model and reasoning effort (provider-side) for later prompts.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when the provider cannot switch models live, or
    /// [`crate::AppError::Provider`] when it rejects the change.
    async fn set_model(&self, model: &kas_domain::ModelChoice) -> AppResult<()>;

    /// Whether [`Self::steer`] can inject input into a running turn on this session.
    fn supports_steering(&self) -> bool {
        false
    }

    /// Injects input into the running turn; never starts one ([`SteerOutcome::NotRunning`]).
    ///
    /// # Errors
    /// Returns [`crate::AppError::Provider`] when the provider rejects or times out the request.
    async fn steer(&self, _input: PromptInput) -> AppResult<SteerOutcome> {
        Ok(SteerOutcome::Unsupported)
    }
}

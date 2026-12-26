//! Composition-root dependency bundle for use cases.

use crate::EventBus;
use crate::ports::{
    AccountUsageRepo, AgentConnector, AgentRepo, AttachmentFiles, AttachmentRepo, Clock,
    EnvGuardFiles, EventLog, FolderScanner, IdGen, LaunchPrep, LimitTimerRepo, McpAccess,
    MessageRepo, PermissionRepo, ProjectAssets, ProjectIdentityUndoRepo, ProjectRepo,
    PromptQueueRepo, TaskRepo, Workspace,
};
use std::path::PathBuf;
use std::sync::Arc;

/// Shared handles to every application port used by services.
#[derive(Clone)]
pub struct Deps {
    /// Project persistence.
    pub projects: Arc<dyn ProjectRepo>,
    /// Agent persistence.
    pub agents: Arc<dyn AgentRepo>,
    /// Task persistence.
    pub tasks: Arc<dyn TaskRepo>,
    /// Mailbox persistence.
    pub messages: Arc<dyn MessageRepo>,
    /// Permission-request persistence.
    pub permissions: Arc<dyn PermissionRepo>,
    /// One-step undo for coordinator identity edits.
    pub identity_undo: Arc<dyn ProjectIdentityUndoRepo>,
    /// Persisted provider limit timers for auto-resume.
    pub limit_timers: Arc<dyn LimitTimerRepo>,
    /// Prompts queued behind a running turn.
    pub prompt_queue: Arc<dyn PromptQueueRepo>,
    /// Latest account-usage snapshots, one per provider.
    pub account_usage: Arc<dyn AccountUsageRepo>,
    /// Project asset files (icons) under the app data directory.
    pub project_assets: Arc<dyn ProjectAssets>,
    /// Chat attachment records.
    pub attachments: Arc<dyn AttachmentRepo>,
    /// Chat attachment file bytes.
    pub attachment_files: Arc<dyn AttachmentFiles>,
    /// Per-agent event timeline.
    pub event_log: Arc<dyn EventLog>,
    /// Provider connector for starting sessions.
    pub connector: Arc<dyn AgentConnector>,
    /// Issues/revokes per-agent MCP credentials for new sessions.
    pub mcp: Arc<dyn McpAccess>,
    /// Git worktree manager.
    pub workspace: Arc<dyn Workspace>,
    /// Folder scanner for project create / inspect / rescan.
    pub folder_scanner: Arc<dyn FolderScanner>,
    /// In-process application event bus.
    pub bus: Arc<dyn EventBus>,
    /// Clock for deterministic time.
    pub clock: Arc<dyn Clock>,
    /// UUID generator.
    pub ids: Arc<dyn IdGen>,
    /// Resolves provider binaries and injects secrets before a session starts.
    pub launch: Arc<dyn LaunchPrep>,
    /// Writes provider `.env*` deny rules into agent worktrees.
    pub env_guard: Arc<dyn EnvGuardFiles>,
    /// Absolute path of the running `kas` binary, injected as `KAS_BIN` on spawn.
    /// `None` leaves the variable unset. The application layer never calls `current_exe`.
    pub kas_bin: Option<PathBuf>,
    /// Project redaction cache, filled by compose after the vault is known.
    pub redaction: Arc<std::sync::OnceLock<Arc<crate::SecretRedaction>>>,
    /// Account-usage refresher, filled by compose; the UI list command nudges it.
    pub account_usage_refresh: Arc<std::sync::OnceLock<Arc<crate::AccountUsageRefresher>>>,
}

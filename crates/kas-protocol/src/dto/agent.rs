//! Agent-related DTOs on the wire.

use crate::dto::CommandRun;
use crate::ids::{AgentId, ProjectId, RepoId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether the agent coordinates work or executes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    /// Coordinates other agents.
    Coordinator,
    /// Executes assigned work.
    Worker,
}

/// How tool permission prompts are handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PermissionMode {
    /// Every permission requires an explicit answer.
    Manual,
    /// File edits are accepted automatically.
    AcceptEdits,
    /// Tools run without interactive prompts.
    Auto,
}

/// Model selection carried on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct ModelChoice {
    /// Provider id string.
    pub provider: String,
    /// Model id within the provider.
    pub model: String,
    /// Optional reasoning-effort hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reasoning_effort: Option<String>,
}

/// Token usage counters on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
pub struct TokenUsage {
    /// Input tokens.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Cache-read tokens.
    pub cache_read: u64,
    /// Cache-write tokens.
    pub cache_write: u64,
}

/// How full an agent's context window is (a snapshot, not billed tokens).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct ContextUsage {
    /// Tokens currently held in the context window.
    pub used_tokens: u64,
    /// Size of the context window, in tokens.
    pub window_tokens: u64,
}

/// Agent lifecycle status on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentStatus {
    /// Record exists but has not been started.
    Created,
    /// Provider session is being established.
    Starting,
    /// Ready between turns.
    Idle,
    /// A turn is in progress.
    Running,
    /// Waiting for a permission decision.
    WaitingPermission,
    /// Blocked on a provider rate or usage limit.
    WaitingLimit {
        /// Provider that hit the limit.
        provider: String,
        /// Optional reset time as Unix milliseconds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        resets_at: Option<UnixMillis>,
    },
    /// Pause requested; waiting for the turn to cancel.
    Pausing,
    /// Session is paused.
    Paused,
    /// Agent was stopped intentionally.
    Stopped,
    /// Agent failed permanently.
    Failed {
        /// Human-readable failure reason.
        reason: String,
    },
    /// Session closed to free resources; wakes on the next message.
    Asleep,
}

/// Agent snapshot on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Agent {
    /// Agent id.
    pub id: AgentId,
    /// Owning project id.
    pub project_id: ProjectId,
    /// Agent name.
    pub name: String,
    /// Role name.
    pub role: String,
    /// Coordinator or worker.
    pub kind: AgentKind,
    /// Selected model.
    pub model: ModelChoice,
    /// Permission handling mode.
    pub permission_mode: PermissionMode,
    /// Current lifecycle status.
    pub status: AgentStatus,
    /// Provider session id, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub session_id: Option<String>,
    /// Working directory placement, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace: Option<AgentWorkspace>,
    /// Accumulated token usage.
    pub token_usage: TokenUsage,
    /// Latest context window occupancy, if the provider reported one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub context_usage: Option<ContextUsage>,
    /// When the agent was removed from the project; absent while it is part of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub removed_at: Option<UnixMillis>,
}

/// One extra repository checkout of an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoCheckout {
    /// Repo id.
    pub repo: String,
    /// Absolute worktree path.
    pub path: String,
}

/// Where an agent's working directory lives (wire form).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentWorkspace {
    /// Agent edits in the project folder.
    InPlace {
        /// Working directory.
        cwd: String,
    },
    /// Agent edits in a git worktree.
    Worktree {
        /// Worktree path.
        cwd: String,
        /// Repo of the cwd checkout. Missing on older payloads and loaded empty.
        #[serde(default)]
        repo: String,
        /// Additional checkouts besides the cwd repo. Missing on older payloads and loaded empty.
        #[serde(default)]
        others: Vec<RepoCheckout>,
        /// Read-only snapshots. Missing on older payloads and loaded empty; omitted when empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<RepoCheckout>>")]
        #[ts(optional)]
        read_only: Vec<RepoCheckout>,
    },
    /// Agent works inside a read-only snapshot and has no branch.
    ReadOnly {
        /// Snapshot used as the working directory.
        cwd: String,
        /// Every snapshot, the cwd one first.
        read_only: Vec<RepoCheckout>,
    },
}

/// A checkout of an agent that holds work found nowhere else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UnsavedCheckout {
    /// Repository of the checkout.
    pub repo: RepoId,
    /// Checkout folder.
    pub path: String,
    /// Branch; `null` when detached.
    pub branch: Option<String>,
    /// First changed or untracked paths.
    pub files: Vec<String>,
    /// All changed or untracked paths.
    pub file_count: u32,
    /// First commits missing from the default branch, `<short id> <subject>`.
    pub commits: Vec<String>,
    /// All commits missing from the default branch.
    pub commit_count: u32,
    /// Why the checkout could not be read; it then counts as holding work.
    pub problem: Option<String>,
}

/// Answer of `remove_agent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AgentRemoval {
    /// False when the agent holds work or runs commands and `confirm` was not set; nothing
    /// was changed then.
    pub removed: bool,
    /// Checkouts with work of their own. They stay on disk.
    pub unsaved: Vec<UnsavedCheckout>,
    /// Commands that were running; removal kills them.
    pub running: Vec<CommandRun>,
}

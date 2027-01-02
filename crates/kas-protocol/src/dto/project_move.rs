//! Moving, copying and moving back a project between connected devices.
//!
//! The app drives every step and talks to both daemons; each daemon only does its own side.
//! The source keeps a [`MoveJobDto`] so a move survives an app restart.

use super::archive::{EntityCount, ImportMode, RepoReport};
use crate::ids::{AgentId, MoveId, ProjectId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Version of the move wire format; a target refuses a higher one.
pub const MOVE_FORMAT_VERSION: u32 = 1;

/// What happens to the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MoveMode {
    /// The project lives on the target afterwards; the source keeps a read-only copy.
    Move,
    /// A separate project with new ids on the target; both stay active.
    Copy,
    /// A moved project returns and replaces the read-only copy on its old device.
    MoveBack,
}

impl MoveMode {
    /// Import mode the target uses for this move.
    #[must_use]
    pub const fn import_mode(self) -> ImportMode {
        match self {
            Self::Move => ImportMode::Merge,
            Self::Copy => ImportMode::Copy,
            Self::MoveBack => ImportMode::Replace,
        }
    }
}

/// A device as the app names it (the daemon itself has no device list).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveDevice {
    /// Device id from the app's device registry.
    pub id: String,
    /// Device name shown to the user.
    pub name: String,
}

/// Marker of a project that moved to another device; the project is read-only while set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectMovedDto {
    /// Device the project moved to.
    pub device: MoveDevice,
    /// When the move finished.
    pub at: UnixMillis,
}

/// Step of a move as the source daemon records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MoveStep {
    /// Writing the archive and the git bundles into the staging folder.
    Exporting {
        /// Bytes written so far.
        done_bytes: u64,
    },
    /// Files are staged; the app copies them to the target and imports there.
    Staged,
    /// The target confirmed the import; for Move and Move back the project is now read-only here.
    Finished {
        /// Project id on the target.
        target_project: ProjectId,
    },
    /// Cancelled by the user; the source is as it was.
    Cancelled,
    /// Failed; the source is as it was.
    Failed {
        /// Plain-language reason.
        message: String,
    },
}

impl MoveStep {
    /// Whether the move can still go on.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self, Self::Exporting { .. } | Self::Staged)
    }
}

/// One file of a move in the staging folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveFileDto {
    /// File name inside the staging folder: `project.agentspace` or `<repo>.bundle`.
    pub name: String,
    /// Size in bytes.
    pub size: u64,
    /// Lowercase hex SHA-256.
    pub sha256: String,
    /// Repo the bundle belongs to; omitted for the archive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repo: Option<String>,
}

/// A move as the source daemon keeps it; at most one open move per project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveJobDto {
    /// Move id; every later step is keyed by it and may be repeated.
    pub id: MoveId,
    /// Project on the source.
    pub project: ProjectId,
    /// Move, copy or move back.
    pub mode: MoveMode,
    /// Target device.
    pub target: MoveDevice,
    /// Current step.
    pub step: MoveStep,
    /// Staged files, once exported.
    pub files: Vec<MoveFileDto>,
    /// Rows per entity file written into the archive; the app compares them with the target.
    pub rows: Vec<EntityCount>,
    /// When the move started.
    pub started_at: UnixMillis,
    /// Last step change.
    pub updated_at: UnixMillis,
}

/// Why a move cannot start yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MoveBlocker {
    /// Agents are working, or commands or merges are running or queued.
    Busy,
    /// A checkout has uncommitted files; the user commits or discards them.
    DirtyFiles {
        /// Repo name.
        repo: String,
    },
    /// A repo has no remote to clone from on the target.
    NoRemote {
        /// Repo name.
        repo: String,
    },
    /// Another move of this project is open.
    MoveOpen {
        /// The open move.
        id: MoveId,
    },
    /// The project already moved away; only Move back from the other device applies.
    AlreadyMoved,
}

/// Work of the project that must end before a move.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct MoveBusy {
    /// Agents that are working.
    pub agents: Vec<MoveAgentRef>,
    /// Commands running or queued.
    pub commands: u32,
    /// Merges queued or running.
    pub merges: u32,
}

/// An agent named in a preflight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveAgentRef {
    /// Agent id.
    pub id: AgentId,
    /// Agent name.
    pub name: String,
}

/// Which checkout of a repo a line is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MoveCheckoutKind {
    /// The project's own checkout.
    Project,
    /// An agent's worktree.
    Agent {
        /// The agent.
        agent: MoveAgentRef,
    },
}

/// A branch with commits its remote does not have; they travel in the repo's bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UnpushedBranch {
    /// Branch name.
    pub branch: String,
    /// Commits the remote does not have.
    pub commits: u32,
}

/// State of one checkout before a move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveCheckout {
    /// Project checkout or agent worktree.
    pub kind: MoveCheckoutKind,
    /// Absolute path on the source.
    pub path: String,
    /// Uncommitted files, relative to the checkout (at most 50; `dirty_total` has the count).
    pub dirty_files: Vec<String>,
    /// All uncommitted files.
    pub dirty_total: u32,
    /// Branches with commits the remote lacks.
    pub unpushed: Vec<UnpushedBranch>,
}

/// One repo of the project before a move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveRepoCheck {
    /// Repo name.
    pub repo: String,
    /// Remote the target clones from; omitted when the repo has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remote_url: Option<String>,
    /// Size of the checkout's git data, for the target's disk check.
    pub size_bytes: u64,
    /// The project checkout first, then each agent worktree.
    pub checkouts: Vec<MoveCheckout>,
}

/// A provider the project's agents use, and their models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveProviderNeed {
    /// Provider id, e.g. `claude`.
    pub provider: String,
    /// Models the agents are set to.
    pub models: Vec<String>,
}

/// Result of [`Command::ProjectMovePreflight`](crate::Command::ProjectMovePreflight) on the
/// source. Changes nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MovePreflight {
    /// Project checked.
    pub project: ProjectId,
    /// Empty when the move can start.
    pub blockers: Vec<MoveBlocker>,
    /// Work that must end first.
    pub busy: MoveBusy,
    /// Repos with their checkouts.
    pub repos: Vec<MoveRepoCheck>,
    /// Estimated archive size in bytes.
    pub archive_estimate_bytes: u64,
    /// Secret names the project uses; their values never move.
    pub secret_names: Vec<String>,
    /// Providers and models the project's agents use.
    pub providers: Vec<MoveProviderNeed>,
    /// Move format of this daemon.
    pub format_version: u32,
}

/// Whether the target can clone one remote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RemoteAccess {
    /// Remote URL as asked.
    pub url: String,
    /// The target reached it with its own git credentials.
    pub ok: bool,
    /// Plain-language reason when it did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
}

/// A provider on the target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveProviderState {
    /// Provider id.
    pub provider: String,
    /// The CLI is installed.
    pub installed: bool,
    /// The CLI is signed in.
    pub signed_in: bool,
    /// Asked models this provider does not list on the target.
    pub missing_models: Vec<String>,
}

/// Result of [`Command::ProjectMoveTargetCheck`](crate::Command::ProjectMoveTargetCheck) on
/// the target. Changes nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveTargetCheck {
    /// Free bytes where the target stages and clones.
    pub free_bytes: u64,
    /// `free_bytes` covers what was asked.
    pub disk_ok: bool,
    /// One line per asked remote.
    pub remotes: Vec<RemoteAccess>,
    /// One line per asked provider.
    pub providers: Vec<MoveProviderState>,
    /// The target reads this move format.
    pub format_ok: bool,
    /// Folder new projects go under by default (`<home>/Projects`), absolute on the target.
    pub default_root: String,
}

/// Where the target puts one repo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveRepoTarget {
    /// Repo name.
    pub repo: String,
    /// Remote to clone from.
    pub remote_url: String,
    /// Absolute folder on the target; must be missing or empty.
    pub into: String,
    /// Staged bundle file name for this repo, when it has unpushed commits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bundle: Option<String>,
}

/// Result of [`Command::ImportMovedProject`](crate::Command::ImportMovedProject) on the target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MoveImportReport {
    /// Move id.
    pub id: MoveId,
    /// Project on the target.
    pub project: ProjectId,
    /// Rows per entity file now on the target, to compare with [`MoveJobDto::rows`].
    pub rows: Vec<EntityCount>,
    /// What happened to each repo.
    pub repos: Vec<RepoReport>,
    /// Secret names the target lacks; the user enters them there.
    pub secrets_missing: Vec<String>,
    /// Plain-language notes, e.g. a model the target provider does not list.
    pub warnings: Vec<String>,
}

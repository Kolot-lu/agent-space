//! Provider rules that keep agents away from the user's `.env*` files.

use crate::AppResult;
use std::path::{Path, PathBuf};

/// How a provider can deny reads of `.env*` files in the user's checkouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnvDenyStyle {
    /// Claude Code `permissions.deny` rules sent with the session as settings. Works for agents
    /// in a worktree and in the project root; no file is written.
    ClaudeSessionSettings,
    /// Cursor CLI `permissions.deny` rules in the agent worktree's `.cursor/cli.json`.
    CursorCliConfig,
    /// `OpenCode` `permission.read` rules in the launch config content; no file is written.
    OpenCodeConfig,
}

impl EnvDenyStyle {
    /// Whether the style writes a file into the agent worktree (see [`EnvGuardFiles`]).
    #[must_use]
    pub const fn writes_worktree_file(self) -> bool {
        matches!(self, Self::CursorCliConfig)
    }
}

/// Result of applying a provider `.env*` deny rule in a worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvGuardOutcome {
    /// The deny file was created or updated.
    Written,
    /// The deny rules were already present, or the style writes no file.
    AlreadyPresent,
    /// Git tracks the target file, so it was left unchanged.
    SkippedTracked {
        /// Worktree-relative path of the tracked file.
        file: PathBuf,
    },
}

/// Writes provider deny rules that keep the user's `.env*` files away from agents.
#[async_trait::async_trait]
pub trait EnvGuardFiles: Send + Sync {
    /// Writes the provider's deny rules for `.env*` files under `protected_roots` (the user's
    /// checkouts, absolute) into `worktree`, and lists the written file in the worktree's git
    /// `info/exclude`. The agent's own worktree stays readable. Idempotent. Never edits a file
    /// git tracks. Styles that write no file return [`EnvGuardOutcome::AlreadyPresent`].
    ///
    /// # Errors
    /// Invalid existing settings, missing git metadata, or I/O.
    async fn apply(
        &self,
        worktree: &Path,
        style: EnvDenyStyle,
        protected_roots: &[PathBuf],
    ) -> AppResult<EnvGuardOutcome>;
}

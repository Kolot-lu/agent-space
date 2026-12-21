//! Worktree files that hide `.env*` from agents.

use crate::AppResult;
use std::path::{Path, PathBuf};

/// How a provider can deny `.env*` reads in an agent worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnvDenyStyle {
    /// Claude Code `permissions.deny` in `.claude/settings.local.json`.
    ClaudeSettings,
    /// Cursor `.cursorignore` entries.
    CursorIgnore,
}

/// Result of applying a provider `.env*` deny rule in a worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvGuardOutcome {
    /// The deny file was created or updated.
    Written,
    /// The deny rule was already present.
    AlreadyPresent,
    /// Git tracks the target file, so it was left unchanged.
    SkippedTracked {
        /// Worktree-relative path of the tracked file.
        file: PathBuf,
    },
}

/// Writes provider deny rules that keep `.env*` away from agents.
#[async_trait::async_trait]
pub trait EnvGuardFiles: Send + Sync {
    /// Writes the provider's `.env*` deny rule into `worktree` and lists the written file in the
    /// worktree's git `info/exclude`. Idempotent. Never edits a file git tracks.
    ///
    /// # Errors
    /// Invalid existing settings, missing git metadata, or I/O.
    async fn apply(&self, worktree: &Path, style: EnvDenyStyle) -> AppResult<EnvGuardOutcome>;
}

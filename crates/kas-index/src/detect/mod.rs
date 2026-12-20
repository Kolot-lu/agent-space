//! Deterministic onboarding scan of a repository folder. No LLM calls.

mod commands;
mod commands_pkg;
mod env;
mod git;
mod git_cfg;
mod mcp;
mod plans;
mod rules;
mod skills;
mod stack;
mod walk;

use crate::error::IndexError;
use std::path::{Path, PathBuf};

pub use commands::{CommandFound, CommandKind};
pub use env::EnvFileFound;
pub use git::GitInfo;
pub use mcp::McpConfigFound;
pub use plans::PlanFileFound;
pub use rules::RuleFileFound;
pub use skills::SkillFound;
pub use stack::{StackItem, StackKind};

/// Everything an onboarding pass can learn from a folder without a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoFindings {
    /// Repository root that was scanned.
    pub root: PathBuf,
    /// Git remotes and default branch, when `.git` is present.
    pub git: Option<GitInfo>,
    /// Language manifests.
    pub stack: Vec<StackItem>,
    /// Rule files.
    pub rule_files: Vec<RuleFileFound>,
    /// `.env*` files with key names only.
    pub env_files: Vec<EnvFileFound>,
    /// MCP configs with server names only.
    pub mcp_configs: Vec<McpConfigFound>,
    /// Skill folders.
    pub skills: Vec<SkillFound>,
    /// Plan-like markdown files.
    pub plan_files: Vec<PlanFileFound>,
    /// Inferred test/lint/build/format commands.
    pub commands: Vec<CommandFound>,
    /// True when the walk stopped at the entry cap.
    pub truncated: bool,
}

/// Scans `root` and returns deterministic onboarding findings.
///
/// # Errors
/// Returns [`IndexError`] when `root` is not a directory or a required read fails.
pub fn detect_repo(root: &Path) -> Result<RepoFindings, IndexError> {
    if !root.is_dir() {
        return Err(IndexError::NotDirectory {
            path: root.display().to_string(),
        });
    }
    let scan = walk::walk_repo(root)?;
    Ok(RepoFindings {
        root: root.to_path_buf(),
        git: git::detect_git(root)?,
        stack: stack::detect_stack(&scan)?,
        rule_files: rules::detect_rules(&scan),
        env_files: env::detect_env(&scan)?,
        mcp_configs: mcp::detect_mcp(&scan)?,
        skills: skills::detect_skills(&scan)?,
        plan_files: plans::detect_plans(&scan)?,
        commands: commands::detect_commands(root, &scan)?,
        truncated: scan.truncated,
    })
}

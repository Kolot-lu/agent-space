//! Deterministic onboarding scan of a repository folder. No LLM calls.

mod commands;
mod commands_pkg;
mod env;
mod git;
mod git_cfg;
mod icons;
mod mcp;
mod plans;
mod rules;
mod skills;
mod stack;
mod walk;

use crate::error::IndexError;
use std::path::Path;

pub use kas_domain::{
    CommandFound, CommandKind, EnvFileFound, GitInfo, IconFormat, IconFound, McpConfigFound,
    PlanFileFound, RepoFindings, RuleFileFound, SkillFound, StackItem, StackKind,
};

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
        icons: icons::detect_icons(&scan),
        truncated: scan.truncated,
    })
}

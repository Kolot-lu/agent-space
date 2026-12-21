//! Skill library files: import, read, materialize into a worktree, remove.

use crate::AppResult;
use kas_domain::{SkillName, SkillSource};
use std::path::{Path, PathBuf};

/// Result of copying a skill into a library root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedSkill {
    /// Name from `SKILL.md` front matter.
    pub name: SkillName,
    /// Description from `SKILL.md` front matter.
    pub description: String,
    /// SHA-256 of relative paths and file bytes, skipping `.git/`.
    pub digest: String,
    /// Directory that now holds the copied files (`<dest_root>/<name>/`).
    pub dir: PathBuf,
}

/// Body of `SKILL.md` and the relative file list of a skill folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillText {
    /// `SKILL.md` without the front-matter block.
    pub body: String,
    /// Relative paths inside the skill folder, size-capped.
    pub files: Vec<String>,
}

/// Copies, reads and materializes skill folders. The service chooses the library root.
#[async_trait::async_trait]
pub trait SkillFiles: Send + Sync {
    /// Copies `source` into a staging dir under `dest_root`, then into
    /// `<dest_root>/<expected>/` only when `SKILL.md` names `expected`. Git sources clone
    /// or fetch into a temp dir under `dest_root` first. The library is left unchanged
    /// when the name does not match.
    ///
    /// # Errors
    /// Missing front matter, name mismatch, path traversal, git failures, or I/O.
    async fn import(
        &self,
        source: &SkillSource,
        dest_root: &Path,
        expected: &SkillName,
    ) -> AppResult<ImportedSkill>;

    /// Reads `SKILL.md` body and the relative file list of `dir`.
    ///
    /// # Errors
    /// Missing folder, missing front matter, or I/O.
    async fn read(&self, dir: &Path) -> AppResult<SkillText>;

    /// Copies `skill_dir` to `<worktree>/<provider_dir>/<name>/`, adds that path to
    /// `.git/info/exclude` once, and removes copies whose names are not in `keep`.
    ///
    /// # Errors
    /// Path traversal in names, or I/O.
    async fn materialize(
        &self,
        skill_dir: &Path,
        worktree: &Path,
        provider_dir: &str,
        keep: &[SkillName],
    ) -> AppResult<()>;

    /// Deletes a skill library folder. Missing folders succeed.
    ///
    /// # Errors
    /// I/O failures other than a missing path.
    async fn remove(&self, dir: &Path) -> AppResult<()>;
}

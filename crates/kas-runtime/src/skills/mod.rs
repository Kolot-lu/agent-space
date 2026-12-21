//! Filesystem [`SkillFiles`](kas_app::ports::SkillFiles): library import and worktree copies.

mod copy;
mod digest;
mod front;
mod import;
mod materialize;

use kas_app::AppResult;
use kas_app::ports::{ImportedSkill, SkillFiles, SkillText};
use kas_domain::{SkillName, SkillSource};
use std::path::Path;

/// Skill folders on the local filesystem.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsSkillFiles;

impl FsSkillFiles {
    /// Creates a skill-files adapter.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl SkillFiles for FsSkillFiles {
    async fn import(
        &self,
        source: &SkillSource,
        dest_root: &Path,
        expected: &SkillName,
    ) -> AppResult<ImportedSkill> {
        import::import_source(source, dest_root, expected).await
    }

    async fn read(&self, dir: &Path) -> AppResult<SkillText> {
        let text = import::read_skill_md(dir)?;
        let front = front::parse_skill_md(&text)?;
        Ok(SkillText {
            body: front.body,
            files: copy::list_files(dir)?,
        })
    }

    async fn materialize(
        &self,
        skill_dir: &Path,
        worktree: &Path,
        provider_dir: &str,
        keep: &[SkillName],
    ) -> AppResult<()> {
        materialize::materialize_skill(skill_dir, worktree, provider_dir, keep)
    }

    async fn remove(&self, dir: &Path) -> AppResult<()> {
        materialize::remove_dir(dir)
    }
}

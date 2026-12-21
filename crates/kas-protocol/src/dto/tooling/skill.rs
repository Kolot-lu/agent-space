//! Listed skills. The view is the settings-screen read model.

use crate::dto::{RoleFilterDto, SkillSourceDto};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One listed skill. Global rows have `global == true`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SkillViewDto {
    /// Skill name. Unique in its scope; mutations key on this name.
    pub name: String,
    /// Short description from `SKILL.md`.
    pub description: String,
    /// Role filter.
    pub roles: RoleFilterDto,
    /// Whether launch offers the skill.
    pub enabled: bool,
    /// Source the files were imported from.
    pub source: SkillSourceDto,
    /// True when the skill lives in the global library.
    pub global: bool,
}

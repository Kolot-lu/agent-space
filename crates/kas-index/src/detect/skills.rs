//! Skill folders that contain `SKILL.md`.

use super::walk::{Scan, read_hit, rel_slash};
use crate::error::IndexError;
use std::path::{Path, PathBuf};

/// A skill folder discovered under a known skills root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFound {
    /// Folder that contains `SKILL.md`, relative to the repository root.
    pub path: PathBuf,
    /// `name` from front matter.
    pub name: Option<String>,
    /// `description` from front matter.
    pub description: Option<String>,
}

/// Finds skills under `.claude/skills`, `.agents/skills` and `skills/`.
pub(crate) fn detect_skills(scan: &Scan) -> Result<Vec<SkillFound>, IndexError> {
    let mut found = Vec::new();
    for file in &scan.files {
        if file.name != "SKILL.md" {
            continue;
        }
        let Some(folder) = file.rel.parent() else {
            continue;
        };
        if !is_skill_folder(folder) {
            continue;
        }
        let Some(text) = read_hit(file)? else {
            continue;
        };
        let (name, description) = front_matter_fields(&text);
        found.push(SkillFound {
            path: folder.to_path_buf(),
            name,
            description,
        });
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(found)
}

fn is_skill_folder(folder: &Path) -> bool {
    let slash = rel_slash(folder);
    slash.starts_with(".claude/skills/")
        || slash.starts_with(".agents/skills/")
        || slash.starts_with("skills/")
        || slash.contains("/.claude/skills/")
        || slash.contains("/.agents/skills/")
        || slash.contains("/skills/")
}

fn front_matter_fields(text: &str) -> (Option<String>, Option<String>) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(yaml) = yaml_block(text) else {
        return (None, None);
    };
    (yaml_key(yaml, "name"), yaml_key(yaml, "description"))
}

fn yaml_block(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("---")?;
    let rest = rest
        .strip_prefix('\n')
        .or_else(|| rest.strip_prefix("\r\n"))?;
    let end = rest.find("\n---").or_else(|| rest.find("\r\n---"))?;
    Some(&rest[..end])
}

fn yaml_key(yaml: &str, key: &str) -> Option<String> {
    yaml.lines().find_map(|raw| {
        let (found, value) = raw.trim().split_once(':')?;
        if found.trim() != key {
            return None;
        }
        let value = unquote(value.trim());
        (!value.is_empty()).then_some(value)
    })
}

fn unquote(value: &str) -> String {
    if let Some(inner) = value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return inner.to_owned();
    }
    if let Some(inner) = value
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        return inner.to_owned();
    }
    value.to_owned()
}

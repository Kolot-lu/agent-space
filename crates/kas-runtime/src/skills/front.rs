//! Parse the simple `---` front-matter block of `SKILL.md`.

use kas_app::{AppError, AppResult};
use kas_domain::SkillName;

/// Name, description and body of a skill markdown file.
pub(super) struct SkillFront {
    pub name: SkillName,
    pub description: String,
    pub body: String,
}

/// Reads required `name` and `description` from a `---` block. No YAML crate.
pub(super) fn parse_skill_md(text: &str) -> AppResult<SkillFront> {
    let rest = text
        .strip_prefix("---")
        .ok_or_else(|| invalid("SKILL.md must start with ---"))?;
    let rest = rest.strip_prefix('\n').unwrap_or(rest);
    let Some((front, body)) = rest.split_once("\n---") else {
        return Err(invalid("SKILL.md front matter is not closed"));
    };
    let body = body.strip_prefix('\n').unwrap_or(body);
    let mut name = None;
    let mut description = None;
    for line in front.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = unquote(value.trim());
        match key.trim() {
            "name" => name = Some(value),
            "description" => description = Some(value),
            _ => {}
        }
    }
    let name = name
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid("SKILL.md front matter needs name"))?;
    let description = description
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid("SKILL.md front matter needs description"))?;
    Ok(SkillFront {
        name: SkillName::new(name).map_err(AppError::from)?,
        description,
        body: body.to_owned(),
    })
}

fn unquote(value: &str) -> String {
    value
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .or_else(|| {
            value
                .strip_prefix('\'')
                .and_then(|inner| inner.strip_suffix('\''))
        })
        .unwrap_or(value)
        .to_owned()
}

fn invalid(message: &str) -> AppError {
    AppError::Validation(message.into())
}

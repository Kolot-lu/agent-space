//! The `.kastemplate` document: one JSON file, format 1.

use super::placeholder::{safe_relative, server_input};
use crate::{AppError, AppResult};
use kas_domain::{
    AutonomyPolicy, ModelChoice, ModelId, ProviderId, ReasoningEffort, RoleName, RuleInput,
    RuleScope, SkillName,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// `format` value this build reads and writes.
pub const TEMPLATE_FORMAT: u32 = 1;
/// Largest text file inside a template skill.
pub(super) const SKILL_FILE_MAX_BYTES: usize = 256 * 1024;
/// Largest template file this build reads.
pub(super) const TEMPLATE_MAX_BYTES: u64 = 8 * 1024 * 1024;
/// File name a git source holds.
pub const TEMPLATE_FILE_NAME: &str = "template.kastemplate";
/// File extension of a template.
pub const TEMPLATE_EXTENSION: &str = "kastemplate";

const NAME_MAX: usize = 80;
const DESCRIPTION_MAX: usize = 400;

/// A role and the model it uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateRole {
    /// Role name.
    pub name: RoleName,
    /// Provider that serves the model.
    pub provider: ProviderId,
    /// Model within the provider.
    pub model: ModelId,
    /// Reasoning effort hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<ReasoningEffort>,
    /// What the role is for. Shown in the template; the app has no per-role instruction
    /// store yet, so applying a template does not write it anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
}

impl TemplateRole {
    /// The model override this role stands for.
    #[must_use]
    pub fn choice(&self) -> ModelChoice {
        ModelChoice {
            provider: self.provider.clone(),
            model: self.model.clone(),
            reasoning_effort: self.reasoning_effort.clone(),
        }
    }
}

/// A rule that is proposed when the template is applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateRule {
    /// One-line rule text.
    pub title: String,
    /// Details and rationale.
    #[serde(default)]
    pub body: String,
    /// `project`, `role:<name>` or `glob:<pattern>`.
    #[serde(default = "project_scope")]
    pub scope: String,
    /// Tags.
    #[serde(default)]
    pub tags: Vec<String>,
}

fn project_scope() -> String {
    "project".to_owned()
}

impl TemplateRule {
    /// The rule input for proposing it, citing `template` as the reason.
    ///
    /// # Errors
    /// [`AppError::Validation`] for an unknown scope.
    pub fn input(&self, template: &str) -> AppResult<RuleInput> {
        let scope: RuleScope = self.scope.parse().map_err(|_| {
            invalid(format!(
                "Rule `{}` has an unknown scope `{}`",
                self.title, self.scope
            ))
        })?;
        Ok(RuleInput {
            title: self.title.clone(),
            body: if self.body.trim().is_empty() {
                self.title.clone()
            } else {
                self.body.clone()
            },
            scope,
            tags: self.tags.clone(),
            reason: Some(format!("From template \"{template}\"")),
        })
    }
}

/// One text file of a skill, relative to the skill folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateFile {
    /// Relative path with `/` separators.
    pub path: String,
    /// File text.
    pub content: String,
}

/// A skill with its files inline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateSkill {
    /// Skill name (also its folder).
    pub name: SkillName,
    /// Files; `SKILL.md` is required.
    pub files: Vec<TemplateFile>,
}

/// The template document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDoc {
    /// Always [`TEMPLATE_FORMAT`].
    pub format: u32,
    /// Display name.
    pub name: String,
    /// Short description.
    #[serde(default)]
    pub description: String,
    /// Roles and models.
    #[serde(default)]
    pub roles: Vec<TemplateRole>,
    /// Rules, applied as proposals.
    #[serde(default)]
    pub rules: Vec<TemplateRule>,
    /// MCP servers in their stored form; secret values are `{"$secret": NAME}`.
    #[serde(default)]
    pub mcp_servers: Vec<Value>,
    /// Skills with inline files.
    #[serde(default)]
    pub skills: Vec<TemplateSkill>,
    /// Autonomy policy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autonomy: Option<AutonomyPolicy>,
}

impl TemplateDoc {
    /// Parses and validates a template file.
    ///
    /// # Errors
    /// [`AppError::Validation`] naming what is wrong with the file.
    pub fn parse(bytes: &[u8]) -> AppResult<Self> {
        let probe: Value = serde_json::from_slice(bytes)
            .map_err(|err| invalid(format!("Not a template file: {err}")))?;
        match probe.get("format").and_then(Value::as_u64) {
            Some(1) => {}
            Some(other) => {
                return Err(invalid(format!(
                    "Unsupported template format {other}; this app reads format {TEMPLATE_FORMAT}"
                )));
            }
            None => {
                return Err(invalid(
                    "Not a template file: `format` is missing".to_owned(),
                ));
            }
        }
        let doc: Self = serde_json::from_value(probe)
            .map_err(|err| invalid(format!("Invalid template: {err}")))?;
        doc.validate()?;
        Ok(doc)
    }

    /// Pretty JSON bytes, ending in a newline.
    ///
    /// # Errors
    /// [`AppError::Runtime`] when serialization fails.
    pub fn to_bytes(&self) -> AppResult<Vec<u8>> {
        let mut bytes = serde_json::to_vec_pretty(self)
            .map_err(|err| AppError::Runtime(format!("write template: {err}")))?;
        bytes.push(b'\n');
        Ok(bytes)
    }

    /// Checks names, sizes, paths and that every server still parses.
    ///
    /// # Errors
    /// [`AppError::Validation`] for the first problem found.
    pub fn validate(&self) -> AppResult<()> {
        if self.format != TEMPLATE_FORMAT {
            return Err(invalid(format!(
                "Unsupported template format {}",
                self.format
            )));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > NAME_MAX {
            return Err(invalid(format!(
                "Template name must be 1-{NAME_MAX} characters"
            )));
        }
        if self.description.chars().count() > DESCRIPTION_MAX {
            return Err(invalid(format!(
                "Template description is longer than {DESCRIPTION_MAX} characters"
            )));
        }
        unique(self.roles.iter().map(|role| role.name.to_string()), "role")?;
        for rule in &self.rules {
            if rule.title.trim().is_empty() {
                return Err(invalid("A rule needs a title".to_owned()));
            }
            rule.input(&self.name)?;
        }
        let mut servers = Vec::new();
        for value in &self.mcp_servers {
            servers.push(server_input(value, |_| None)?.name().to_string());
        }
        unique(servers.into_iter(), "MCP server")?;
        unique(
            self.skills.iter().map(|skill| skill.name.to_string()),
            "skill",
        )?;
        self.skills.iter().try_for_each(check_skill)
    }
}

fn check_skill(skill: &TemplateSkill) -> AppResult<()> {
    let label = skill.name.to_string();
    if skill.files.iter().all(|file| file.path != "SKILL.md") {
        return Err(invalid(format!("Skill `{label}` has no SKILL.md")));
    }
    unique(
        skill.files.iter().map(|file| file.path.clone()),
        "skill file",
    )?;
    for file in &skill.files {
        if !safe_relative(&file.path) {
            return Err(invalid(format!(
                "Skill `{label}`: unsafe path `{}`",
                file.path
            )));
        }
        if file.content.len() > SKILL_FILE_MAX_BYTES {
            return Err(invalid(format!(
                "Skill `{label}`: `{}` is larger than 256 KB",
                file.path
            )));
        }
    }
    Ok(())
}

fn unique(names: impl Iterator<Item = String>, what: &str) -> AppResult<()> {
    let mut seen = BTreeSet::new();
    for name in names {
        if !seen.insert(name.clone()) {
            return Err(invalid(format!("Duplicate {what} `{name}`")));
        }
    }
    Ok(())
}

fn invalid(message: String) -> AppError {
    AppError::Validation(message)
}

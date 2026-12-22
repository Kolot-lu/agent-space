//! Project template payloads on the wire.

use crate::ids::ProjectId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What to import a template from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TemplateSourceDto {
    /// A `.kastemplate` file on the daemon machine.
    File {
        /// Absolute path of the file.
        path: String,
    },
    /// A git repository holding `template.kastemplate`.
    Git {
        /// Repository URL.
        url: String,
        /// Sub-folder of the repository, when the file is not at its root.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        path: Option<String>,
    },
}

/// Where a template in the gallery comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TemplateOriginDto {
    /// Ships with the app.
    Starter,
    /// Imported from a file.
    File {
        /// Path the file was read from.
        path: String,
    },
    /// Imported from a git repository.
    Git {
        /// Repository URL.
        url: String,
        /// Sub-folder of the repository.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        path: Option<String>,
    },
}

/// Item counts of a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateCountsDto {
    /// Roles.
    pub roles: u32,
    /// Rules.
    pub rules: u32,
    /// MCP servers.
    pub mcp_servers: u32,
    /// Skills.
    pub skills: u32,
    /// Whether the template carries an autonomy policy.
    pub autonomy: bool,
}

/// One gallery card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateSummaryDto {
    /// `starter-…` for starters, a UUID for imported templates.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Starter or imported.
    pub origin: TemplateOriginDto,
    /// Unix seconds of the import; absent for starters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub imported_at: Option<i64>,
    /// Item counts.
    pub counts: TemplateCountsDto,
}

/// A role of a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateRoleDto {
    /// Role name.
    pub name: String,
    /// Provider id.
    pub provider: String,
    /// Model id.
    pub model: String,
    /// What the role is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub instructions: Option<String>,
}

/// A rule of a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateRuleDto {
    /// One-line rule text.
    pub title: String,
    /// `project`, `role:<name>` or `glob:<pattern>`.
    pub scope: String,
}

/// An MCP server of a template; secret values never appear, only their names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateServerDto {
    /// Server name.
    pub name: String,
    /// `stdio` or `http`.
    pub kind: String,
    /// Command line or URL.
    pub target: String,
    /// Secret names the server needs.
    pub secrets: Vec<String>,
}

/// A skill of a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateSkillDto {
    /// Skill name.
    pub name: String,
    /// Number of files.
    pub files: u32,
}

/// The autonomy policy of a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateAutonomyDto {
    /// `manual`, `semi` or `auto`.
    pub mode: String,
    /// Failures of one task before autonomy stops.
    pub max_consecutive_failures: u8,
    /// Whether the reviewer agent is on.
    pub reviewer: bool,
}

/// A template with its content, for the detail panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateDto {
    /// Card data.
    pub summary: TemplateSummaryDto,
    /// Roles with their models.
    pub roles: Vec<TemplateRoleDto>,
    /// Rules.
    pub rules: Vec<TemplateRuleDto>,
    /// MCP servers.
    pub mcp_servers: Vec<TemplateServerDto>,
    /// Skills.
    pub skills: Vec<TemplateSkillDto>,
    /// Autonomy policy, when the template has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub autonomy: Option<TemplateAutonomyDto>,
}

/// What applying one item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TemplateChangeOpDto {
    /// Added (`+`).
    Add,
    /// Conflicts; the current value is kept (`~`).
    Keep,
    /// Already present (`=`).
    Same,
}

/// Which part of a template an item belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TemplateItemKindDto {
    /// A role and its model.
    Role,
    /// One or more rules.
    Rule,
    /// An MCP server.
    McpServer,
    /// A skill.
    Skill,
    /// The autonomy policy.
    Autonomy,
}

/// One line of the apply preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateChangeDto {
    /// Add, keep or same.
    pub op: TemplateChangeOpDto,
    /// Part of the template.
    pub kind: TemplateItemKindDto,
    /// What the line is about.
    pub label: String,
    /// Why, when it needs saying; empty otherwise.
    pub note: String,
}

/// Result of [`Command::PreviewTemplate`](crate::Command::PreviewTemplate); nothing was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplatePreviewDto {
    /// Lines in template order.
    pub changes: Vec<TemplateChangeDto>,
    /// Lines that add something.
    pub added: u32,
    /// Lines that keep the current value or are already present.
    pub skipped: u32,
    /// Secret names the template uses that the project does not have.
    pub missing_secrets: Vec<String>,
}

/// Result of [`Command::ApplyTemplate`](crate::Command::ApplyTemplate).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TemplateApplyReportDto {
    /// The changeset that holds the items; absent when nothing needed adding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub changeset: Option<String>,
    /// Project the template was applied to.
    pub project: ProjectId,
    /// Items applied now.
    pub applied: u32,
    /// Items waiting for approval.
    pub pending: u32,
    /// Lines kept or already present.
    pub skipped: u32,
    /// One line per item that failed.
    pub failed: Vec<String>,
    /// Secret names the project still needs.
    pub missing_secrets: Vec<String>,
}

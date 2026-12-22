//! Views, previews and reports of the template service.

use super::format::TemplateDoc;
use crate::ports::StoredSource;
use kas_domain::ChangesetId;
use std::path::PathBuf;

/// Where a template in the gallery comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateOrigin {
    /// Ships with the app; cannot be removed.
    Starter,
    /// Imported by the user.
    Imported(StoredSource),
}

/// Item counts of a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TemplateCounts {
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

impl TemplateCounts {
    pub(super) fn of(doc: &TemplateDoc) -> Self {
        let count = |len: usize| u32::try_from(len).unwrap_or(u32::MAX);
        Self {
            roles: count(doc.roles.len()),
            rules: count(doc.rules.len()),
            mcp_servers: count(doc.mcp_servers.len()),
            skills: count(doc.skills.len()),
            autonomy: doc.autonomy.is_some(),
        }
    }
}

/// One gallery card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSummary {
    /// `starter-…` for starters, a UUID for imported templates.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Starter or imported (with its source).
    pub origin: TemplateOrigin,
    /// Unix seconds of the import; `None` for starters.
    pub imported_at: Option<i64>,
    /// Item counts.
    pub counts: TemplateCounts,
}

/// A template with its full content.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    /// Card data.
    pub summary: TemplateSummary,
    /// The document.
    pub doc: TemplateDoc,
}

/// What to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateSource {
    /// A `.kastemplate` file.
    File {
        /// File to read.
        path: PathBuf,
    },
    /// A git repository with `template.kastemplate`.
    Git {
        /// Repository URL.
        url: String,
        /// Sub-folder holding the file, when it is not at the root.
        path: Option<String>,
    },
}

/// What applying one item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeOp {
    /// Added (`+`).
    Add,
    /// Conflicts with the project; the current value is kept (`~`).
    Keep,
    /// Already present (`=`).
    Same,
}

/// Which part of a template an item belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateChange {
    /// Add, keep or same.
    pub op: ChangeOp,
    /// Part of the template.
    pub kind: ItemKind,
    /// What the line is about.
    pub label: String,
    /// Why, when it needs saying.
    pub note: String,
}

/// What applying a template would do to a project. Nothing was written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TemplatePreview {
    /// Lines in template order: roles, rules, MCP servers, skills, autonomy.
    pub changes: Vec<TemplateChange>,
    /// Secret names the template uses that the project does not have.
    pub missing_secrets: Vec<String>,
}

impl TemplatePreview {
    /// Lines that [`ChangeOp::Add`] something.
    #[must_use]
    pub fn added(&self) -> u32 {
        self.count(|op| op == ChangeOp::Add)
    }

    /// Lines that keep the current value or are already present.
    #[must_use]
    pub fn skipped(&self) -> u32 {
        self.count(|op| op != ChangeOp::Add)
    }

    fn count(&self, keep: impl Fn(ChangeOp) -> bool) -> u32 {
        let total = self.changes.iter().filter(|line| keep(line.op)).count();
        u32::try_from(total).unwrap_or(u32::MAX)
    }
}

/// Result of applying a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateApplyReport {
    /// The changeset that holds the applied items; `None` when nothing needed adding.
    pub changeset: Option<ChangesetId>,
    /// Items applied now.
    pub applied: u32,
    /// Items left pending approval (applying as an agent).
    pub pending: u32,
    /// Lines kept or already present.
    pub skipped: u32,
    /// One line per item that failed.
    pub failed: Vec<String>,
    /// Secret names the project still needs.
    pub missing_secrets: Vec<String>,
}

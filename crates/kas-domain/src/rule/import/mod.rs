//! Deterministic import and export of project-rule files. Pure, no I/O.

mod front;
mod lines;
mod render;
mod scan;
mod split;
mod text;

pub use text::{make_title, rule_import_source, without_import_source};

use super::{RuleGlob, RuleScope};
use crate::PlanNodeId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Source format of a rules file the user can import or export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleFileFormat {
    /// `AGENTS.md` in any folder.
    AgentsMd,
    /// `CLAUDE.md` in any folder.
    ClaudeMd,
    /// `.cursor/rules/<name>.mdc`.
    CursorMdc,
}

impl RuleFileFormat {
    /// Detects a format from a repo-relative path. Names are case-sensitive.
    #[must_use]
    pub fn detect(path: &str) -> Option<Self> {
        let path = path.replace('\\', "/");
        let name = path.rsplit('/').next().unwrap_or(path.as_str());
        if name == "AGENTS.md" {
            return Some(Self::AgentsMd);
        }
        if name == "CLAUDE.md" {
            return Some(Self::ClaudeMd);
        }
        if is_cursor_mdc(&path, name) {
            return Some(Self::CursorMdc);
        }
        None
    }
}

/// One atomic rule candidate split out of a source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportCandidate {
    /// Section heading, or a title for a heading-less file.
    pub title: String,
    /// Section text, trimmed, ending with a `Source:` reference when the path is known.
    pub body: String,
    /// File-level scope (Project, or Glob for a single `.mdc` pattern).
    pub scope: RuleScope,
    /// Always empty: the heading is the title.
    pub tags: Vec<String>,
    /// 1-based line of the section heading (or of the file body).
    pub line: u32,
}

/// One rendered export file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportFile {
    /// Repo-relative path (`AGENTS.md`, `CLAUDE.md` or `.cursor/rules/<slug>.mdc`).
    pub path: String,
    /// File contents, always ending with a newline.
    pub content: String,
}

/// Splits `text` into at most 200 rule candidates, in file order: one per heading section,
/// or one for a file without headings. Checklists, lead-ins, link-only lines and short
/// fragments never become rules.
#[must_use]
pub fn split_rules(format: RuleFileFormat, text: &str) -> Vec<ImportCandidate> {
    split::split_rules(format, None, text)
}

/// Same as [`split_rules`], with each body ending in `Source: <source> § <heading>`, the key
/// that keeps re-imports of the same section idempotent (see [`rule_import_source`]).
#[must_use]
pub fn split_rule_file(format: RuleFileFormat, source: &str, text: &str) -> Vec<ImportCandidate> {
    split::split_rules(format, Some(source), text)
}

/// Renders active rules into the given format. `module_names` labels Module groups.
#[must_use]
#[allow(clippy::implicit_hasher)] // contract signature is `&HashMap<PlanNodeId, String>`
pub fn render_rules(
    format: RuleFileFormat,
    rules: &[(String, String, RuleScope)],
    module_names: &HashMap<PlanNodeId, String>,
) -> Vec<ExportFile> {
    render::render_rules(format, rules, module_names)
}

fn is_cursor_mdc(path: &str, name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".mdc") else {
        return false;
    };
    if stem.is_empty() {
        return false;
    }
    let Some(parent) = path.strip_suffix(name) else {
        return false;
    };
    let parent = parent.trim_end_matches('/');
    parent == ".cursor/rules" || parent.ends_with("/.cursor/rules")
}

pub(crate) fn glob_scope(pattern: &str) -> Option<RuleScope> {
    RuleGlob::new(pattern).ok().map(RuleScope::Glob)
}

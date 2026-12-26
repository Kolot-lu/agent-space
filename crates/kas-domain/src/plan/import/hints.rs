//! Caller hints that steer the markdown parser for unusual plan layouts.

use super::status::Extra;
use serde::{Deserialize, Serialize};

/// Optional parse hints; every field defaults to "auto".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParseHints {
    /// Heading level (1–6) whose headings are phases.
    pub phase_level: Option<u8>,
    /// Case-insensitive text; headings containing it are phases.
    pub phase_pattern: Option<String>,
    /// Heading level whose headings are top-level areas.
    pub area_level: Option<u8>,
    /// Heading level whose headings are modules.
    pub module_level: Option<u8>,
    /// Extra words that mean done.
    pub done_words: Vec<String>,
    /// Extra words that mean todo.
    pub todo_words: Vec<String>,
    /// Headings containing one of these (case-insensitive) are skipped with their content.
    pub ignore_sections: Vec<String>,
    /// Files whose path contains one of these are skipped.
    pub ignore_files: Vec<String>,
}

/// Hints with the words lower-cased once.
pub(super) struct Ctx<'a> {
    pub(super) hints: &'a ParseHints,
    done: Vec<String>,
    todo: Vec<String>,
    sections: Vec<String>,
    pattern: Option<String>,
}

impl<'a> Ctx<'a> {
    pub(super) fn new(hints: &'a ParseHints) -> Self {
        let lower = |words: &[String]| -> Vec<String> {
            words
                .iter()
                .map(|w| w.trim().to_lowercase())
                .filter(|w| !w.is_empty())
                .collect()
        };
        Self {
            hints,
            done: lower(&hints.done_words),
            todo: lower(&hints.todo_words),
            sections: lower(&hints.ignore_sections),
            pattern: hints
                .phase_pattern
                .as_ref()
                .map(|p| p.trim().to_lowercase())
                .filter(|p| !p.is_empty()),
        }
    }

    pub(super) fn extra(&self) -> Extra<'_> {
        Extra {
            done: &self.done,
            todo: &self.todo,
        }
    }

    pub(super) fn ignores_section(&self, heading: &str) -> bool {
        let lower = heading.to_lowercase();
        self.sections.iter().any(|s| lower.contains(s.as_str()))
    }

    pub(super) fn ignores_file(&self, path: &str) -> bool {
        self.hints
            .ignore_files
            .iter()
            .any(|f| !f.trim().is_empty() && path.contains(f.trim()))
    }

    pub(super) fn is_phase_heading(&self, level: u8, text: &str) -> bool {
        self.hints.phase_level == Some(level)
            || self
                .pattern
                .as_ref()
                .is_some_and(|p| text.to_lowercase().contains(p.as_str()))
    }
}

//! Rule-file discovery using [`RuleFileFormat::detect`].

use super::walk::{FileHit, Scan, rel_slash};
use kas_domain::{RuleFileFormat, RuleFileFound};

/// Finds `AGENTS.md`, `CLAUDE.md`, `.cursor/rules/*.mdc` and Copilot instructions.
pub(crate) fn detect_rules(scan: &Scan) -> Vec<RuleFileFound> {
    let mut found = Vec::new();
    for file in &scan.files {
        if let Some(rule) = rule_file(file) {
            found.push(rule);
        }
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    found
}

fn rule_file(file: &FileHit) -> Option<RuleFileFound> {
    let slash = rel_slash(&file.rel);
    if let Some(format) = RuleFileFormat::detect(&slash) {
        return Some(RuleFileFound {
            path: file.rel.clone(),
            format: Some(format),
        });
    }
    if slash == ".github/copilot-instructions.md"
        || slash.ends_with("/.github/copilot-instructions.md")
    {
        return Some(RuleFileFound {
            path: file.rel.clone(),
            format: None,
        });
    }
    None
}

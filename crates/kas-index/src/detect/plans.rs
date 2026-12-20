//! Candidate plan markdown files scored from headings and checkboxes.

use super::walk::{FileHit, Scan, read_hit, rel_slash};
use crate::error::IndexError;
use kas_domain::RuleFileFormat;
use std::path::PathBuf;

/// A markdown file that looks like a project plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanFileFound {
    /// Path relative to the repository root.
    pub path: PathBuf,
    /// Score 0–100; only files scoring at least 40 are kept.
    pub score: u8,
    /// ATX heading count.
    pub headings: usize,
    /// `- [ ]` / `- [x]` item count.
    pub checkboxes: usize,
}

const PLAN_WORDS: &[&str] = &["phase", "milestone", "roadmap", "todo", "tasks"];
const MIN_SCORE: u8 = 40;

/// Finds plan-like markdown outside rule files and README/CHANGELOG/LICENSE.
pub(crate) fn detect_plans(scan: &Scan) -> Result<Vec<PlanFileFound>, IndexError> {
    let mut found = Vec::new();
    for file in &scan.files {
        if !is_plan_candidate(file) {
            continue;
        }
        let Some(text) = read_hit(file)? else {
            continue;
        };
        let scored = score_markdown(&text);
        if scored.value >= MIN_SCORE {
            found.push(PlanFileFound {
                path: file.rel.clone(),
                score: scored.value,
                headings: scored.headings,
                checkboxes: scored.checkboxes,
            });
        }
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(found)
}

fn is_plan_candidate(file: &FileHit) -> bool {
    if !file.name.to_ascii_lowercase().ends_with(".md") {
        return false;
    }
    let slash = rel_slash(&file.rel);
    if RuleFileFormat::detect(&slash).is_some() {
        return false;
    }
    if slash == ".github/copilot-instructions.md"
        || slash.ends_with("/.github/copilot-instructions.md")
    {
        return false;
    }
    !is_excluded_doc(&file.name)
}

fn is_excluded_doc(name: &str) -> bool {
    let stem = name
        .rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_ascii_lowercase();
    matches!(stem.as_str(), "readme" | "changelog" | "license")
}

struct Score {
    value: u8,
    headings: usize,
    checkboxes: usize,
}

fn score_markdown(text: &str) -> Score {
    let mut headings = 0_usize;
    let mut plan_headings = 0_usize;
    let mut checkboxes = 0_usize;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('#') {
            headings += 1;
            let title = line.trim_start_matches('#').trim().to_ascii_lowercase();
            if PLAN_WORDS.iter().any(|word| title.contains(word)) {
                plan_headings += 1;
            }
        }
        if is_checkbox(line) {
            checkboxes += 1;
        }
    }
    let heading_part = plan_headings.saturating_mul(15).min(60);
    let box_part = checkboxes.saturating_mul(2).min(40);
    let total = heading_part.saturating_add(box_part).min(100);
    Score {
        value: u8::try_from(total).unwrap_or(100),
        headings,
        checkboxes,
    }
}

fn is_checkbox(line: &str) -> bool {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "));
    let Some(rest) = rest else {
        return false;
    };
    rest.starts_with("[ ]") || rest.starts_with("[x]") || rest.starts_with("[X]")
}

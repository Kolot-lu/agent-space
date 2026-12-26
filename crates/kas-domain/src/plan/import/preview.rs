//! Short structural preview of a parsed plan for the coordinator (size bounded).

use super::{ImportStatus, ImportTask, ParsedPlan};

const ITEMS_PER_PHASE: usize = 5;
const MAX_PHASES_SHOWN: usize = 15;
const MAX_WARNINGS: usize = 10;
const TITLE_SHOWN: usize = 60;
const IMPLIED_WARN_PERCENT: usize = 20;

fn counts(tasks: &[&ImportTask]) -> String {
    let n = |s: ImportStatus| tasks.iter().filter(|t| t.status == s).count();
    format!(
        "{} items ({} done, {} in progress, {} todo)",
        tasks.len(),
        n(ImportStatus::Done),
        n(ImportStatus::InProgress),
        n(ImportStatus::Todo)
    )
}

fn status_word(status: ImportStatus) -> &'static str {
    match status {
        ImportStatus::Todo => "todo",
        ImportStatus::InProgress => "in_progress",
        ImportStatus::Done => "done",
    }
}

fn item_line(task: &ImportTask) -> String {
    let title: String = task.title.chars().take(TITLE_SHOWN).collect();
    let mark = if task.implied { "~" } else { "" };
    format!(
        "  - [{}{mark}] {title} ({}:{})",
        status_word(task.status),
        task.source.file,
        task.source.line
    )
}

impl ParsedPlan {
    /// Quality warnings the coordinator should look at before applying.
    #[must_use]
    pub fn quality_warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.tasks.is_empty() {
            out.push("no tasks found: try parse hints or an outline".to_owned());
        }
        if self.phases.is_empty() {
            out.push("no phases found".to_owned());
        }
        let implied = self.tasks.iter().filter(|t| t.implied).count();
        if !self.tasks.is_empty() && implied * 100 / self.tasks.len() >= IMPLIED_WARN_PERCENT {
            out.push(format!(
                "{} % of items have no explicit status (shown as ~)",
                implied * 100 / self.tasks.len()
            ));
        }
        if self.unmapped > 0 {
            out.push(format!("{} headings were not mapped", self.unmapped));
        }
        out.extend(self.warnings.iter().cloned());
        out
    }

    /// Phases with counts and the first items of each, plus quality warnings. At most about
    /// 110 short lines whatever the plan size.
    #[must_use]
    pub fn preview(&self) -> String {
        let all: Vec<&ImportTask> = self.tasks.iter().collect();
        let mut lines = vec![format!(
            "Plan preview: {} phases, {} nodes, {}",
            self.phases.len(),
            self.nodes.len(),
            counts(&all)
        )];
        let mut groups: Vec<(String, Vec<&ImportTask>)> = self
            .phases
            .iter()
            .map(|p| {
                let items = all
                    .iter()
                    .copied()
                    .filter(|t| t.phase == Some(p.number))
                    .collect();
                (format!("Phase {} {}", p.number, p.name), items)
            })
            .collect();
        let loose: Vec<&ImportTask> = all.iter().copied().filter(|t| t.phase.is_none()).collect();
        if !loose.is_empty() {
            groups.push(("No phase".to_owned(), loose));
        }
        for (name, items) in groups.iter().take(MAX_PHASES_SHOWN) {
            lines.push(format!("{name}: {}", counts(items)));
            lines.extend(items.iter().take(ITEMS_PER_PHASE).map(|t| item_line(t)));
            if items.len() > ITEMS_PER_PHASE {
                lines.push(format!("  … {} more", items.len() - ITEMS_PER_PHASE));
            }
        }
        if groups.len() > MAX_PHASES_SHOWN {
            lines.push(format!("… {} more groups", groups.len() - MAX_PHASES_SHOWN));
        }
        let warnings = self.quality_warnings();
        if !warnings.is_empty() {
            lines.push("Warnings:".to_owned());
            lines.extend(
                warnings
                    .iter()
                    .take(MAX_WARNINGS)
                    .map(|w| format!("  - {w}")),
            );
            if warnings.len() > MAX_WARNINGS {
                lines.push(format!("  … {} more", warnings.len() - MAX_WARNINGS));
            }
        }
        lines.join("\n")
    }
}

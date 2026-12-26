//! Coordinator-built outline: the fallback for plan formats the parser does not handle.

use super::refs::{check_plan_file_path, clean_path};
use super::{
    ImportNode, ImportPhase, ImportStatus, ImportTask, MAX_IMPORT_NODES, MAX_IMPORT_TASKS,
    ParsedPlan,
};
use crate::plan::{PlanNodeKind, SourceRef};
use serde::{Deserialize, Serialize};

const MAX_DEPTH: usize = 6;
const TITLE_MAX: usize = 120;
const TEXT_MAX: usize = 3900;
const PLACEHOLDER_FILE: &str = "(outline)";

/// An outline was refused; the message names the entry.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct OutlineError(pub String);

/// One entry: with children it is a node, without children it is a task.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutlineEntry {
    /// Title (1–120 characters).
    pub title: String,
    /// `todo`, `in_progress` or `done`; none = todo (shown as implied).
    pub status: Option<String>,
    /// Spec for a task, description for a node.
    pub text: String,
    /// Where the entry came from (a plan file, `.md`/`.markdown`/`.txt`).
    pub source: Option<SourceRef>,
    /// Repo-relative paths.
    pub paths: Vec<String>,
    /// Symbol names.
    pub symbols: Vec<String>,
    /// Mention keys.
    pub keys: Vec<String>,
    /// Child entries.
    pub children: Vec<OutlineEntry>,
}

/// A phase with its entries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutlinePhase {
    /// Number (1-based); none = next free.
    pub number: Option<u32>,
    /// Name (1–80 characters).
    pub name: String,
    /// Where it came from.
    pub source: Option<SourceRef>,
    /// Entries of the phase.
    pub entries: Vec<OutlineEntry>,
}

/// The whole outline.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outline {
    /// Phases in order.
    pub phases: Vec<OutlinePhase>,
    /// Entries that belong to no phase.
    pub entries: Vec<OutlineEntry>,
}

/// Parses an outline status word.
pub(super) fn parse_status(word: &str) -> Option<ImportStatus> {
    match word.trim().to_lowercase().as_str() {
        "todo" | "open" | "pending" | "planned" => Some(ImportStatus::Todo),
        "in_progress" | "in-progress" | "wip" | "doing" => Some(ImportStatus::InProgress),
        "done" | "complete" | "completed" | "finished" => Some(ImportStatus::Done),
        _ => None,
    }
}

fn source_of(entry: Option<&SourceRef>, what: &str) -> Result<SourceRef, OutlineError> {
    let Some(src) = entry else {
        return Ok(SourceRef {
            file: PLACEHOLDER_FILE.to_owned(),
            line: 0,
        });
    };
    let file = check_plan_file_path(&src.file)
        .map_err(|e| OutlineError(format!("{what}: source \"{}\": {e}", src.file)))?;
    if src.line > 10_000_000 {
        return Err(OutlineError(format!("{what}: source line out of range")));
    }
    Ok(SourceRef {
        file,
        line: src.line,
    })
}

struct Walk {
    plan: ParsedPlan,
}

impl Walk {
    fn entry(
        &mut self,
        e: &OutlineEntry,
        parent: Option<usize>,
        phase: Option<u32>,
        depth: usize,
    ) -> Result<(), OutlineError> {
        let title = e.title.trim();
        let what = format!("entry \"{}\"", title.chars().take(40).collect::<String>());
        if title.is_empty() || title.chars().count() > TITLE_MAX {
            return Err(OutlineError(format!(
                "{what}: title must be 1–{TITLE_MAX} characters"
            )));
        }
        if depth >= MAX_DEPTH {
            return Err(OutlineError(format!(
                "{what}: nested deeper than {MAX_DEPTH} levels"
            )));
        }
        if e.text.chars().count() > TEXT_MAX {
            return Err(OutlineError(format!(
                "{what}: text longer than {TEXT_MAX} characters"
            )));
        }
        let source = source_of(e.source.as_ref(), &what)?;
        let mut paths = Vec::new();
        for raw in &e.paths {
            paths.push(
                clean_path(raw)
                    .ok_or_else(|| OutlineError(format!("{what}: bad path \"{raw}\"")))?,
            );
        }
        if e.children.is_empty() {
            return self.task(e, (title, source, paths), (parent, phase), &what);
        }
        if self.plan.nodes.len() >= MAX_IMPORT_NODES {
            return Err(OutlineError(format!("more than {MAX_IMPORT_NODES} nodes")));
        }
        let kind = match depth {
            0 => PlanNodeKind::Area,
            1 => PlanNodeKind::Module,
            _ => PlanNodeKind::Feature,
        };
        let kind = if parent.is_none() {
            PlanNodeKind::Area
        } else {
            kind
        };
        self.plan.nodes.push(ImportNode {
            parent,
            kind,
            title: title.to_owned(),
            description: e.text.clone(),
            source,
            paths,
        });
        let idx = self.plan.nodes.len() - 1;
        for child in &e.children {
            self.entry(child, Some(idx), phase, depth + 1)?;
        }
        Ok(())
    }

    fn task(
        &mut self,
        e: &OutlineEntry,
        (title, source, paths): (&str, SourceRef, Vec<String>),
        (node, phase): (Option<usize>, Option<u32>),
        what: &str,
    ) -> Result<(), OutlineError> {
        if self.plan.tasks.len() >= MAX_IMPORT_TASKS {
            return Err(OutlineError(format!("more than {MAX_IMPORT_TASKS} tasks")));
        }
        let status = match &e.status {
            Some(word) => Some(parse_status(word).ok_or_else(|| {
                OutlineError(format!(
                    "{what}: unknown status \"{word}\" (todo, in_progress, done)"
                ))
            })?),
            None => None,
        };
        self.plan.tasks.push(ImportTask {
            title: title.to_owned(),
            spec: e.text.clone(),
            status: status.unwrap_or(ImportStatus::Todo),
            implied: status.is_none(),
            node,
            phase,
            source,
            paths,
            symbols: e.symbols.clone(),
            keys: e.keys.clone(),
        });
        Ok(())
    }
}

/// Validates `outline` and converts it into the same [`ParsedPlan`] the parser produces.
///
/// # Errors
/// [`OutlineError`] naming the first bad entry: empty or long title, unknown status, a source or
/// path that is absolute / has `..` / is a protected `.env*` file / is not a plan file, duplicate
/// or zero phase numbers, nesting deeper than 6 levels, or more than the import caps.
pub fn outline_to_plan(outline: &Outline) -> Result<ParsedPlan, OutlineError> {
    let mut walk = Walk {
        plan: ParsedPlan::default(),
    };
    for phase in &outline.phases {
        let name = phase.name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(OutlineError(
                "phase name must be 1–80 characters".to_owned(),
            ));
        }
        let number = match phase.number {
            Some(0) => return Err(OutlineError(format!("phase \"{name}\": number 0"))),
            Some(n) => n,
            None => walk.plan.phases.iter().map(|p| p.number).max().unwrap_or(0) + 1,
        };
        if walk.plan.phases.iter().any(|p| p.number == number) {
            return Err(OutlineError(format!("phase number {number} used twice")));
        }
        let source = source_of(phase.source.as_ref(), &format!("phase \"{name}\""))?;
        walk.plan.phases.push(ImportPhase {
            number,
            name: name.to_owned(),
            source,
        });
        for e in &phase.entries {
            walk.entry(e, None, Some(number), 0)?;
        }
    }
    for e in &outline.entries {
        walk.entry(e, None, None, 0)?;
    }
    Ok(walk.plan)
}

//! Deterministic check of imported status against code-map and git evidence.

use super::refs::parse_refs;
use super::{ImportStatus, ImportTask};
use crate::plan::Reconciliation;
use std::collections::{BTreeSet, HashSet};

const MIN_TITLE_MATCH: usize = 12;

/// What exists in the project: indexed paths and symbols, and lower-cased git subjects.
#[derive(Debug, Default, Clone)]
pub struct Evidence {
    paths: BTreeSet<String>,
    symbols: HashSet<String>,
    subjects: Vec<String>,
}

impl Evidence {
    /// Builds evidence from indexed file paths, symbol names and git commit subjects.
    #[must_use]
    pub fn new(
        paths: impl IntoIterator<Item = String>,
        symbols: impl IntoIterator<Item = String>,
        subjects: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            paths: paths.into_iter().collect(),
            symbols: symbols.into_iter().collect(),
            subjects: subjects.into_iter().map(|s| s.to_lowercase()).collect(),
        }
    }

    fn has_path(&self, path: &str) -> bool {
        if self.paths.contains(path) {
            return true;
        }
        let prefix = format!("{}/", path.trim_end_matches('/'));
        self.paths
            .range(prefix.clone()..)
            .next()
            .is_some_and(|p| p.starts_with(&prefix))
    }

    fn mentions(&self, title: &str, keys: &[String]) -> bool {
        let title = title.trim().to_lowercase();
        self.subjects.iter().any(|s| {
            keys.iter().any(|k| mentions_key(s, k))
                || (title.chars().count() >= MIN_TITLE_MATCH && s.contains(&title))
        })
    }
}

/// True when `subject` contains `key` not glued to more digits (`ABC-1` is not in `ABC-12`).
fn mentions_key(subject: &str, key: &str) -> bool {
    let key = key.to_lowercase();
    subject.match_indices(&key).any(|(at, _)| {
        !subject[at + key.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
    })
}

/// Verdict for one item. Done-marked: refs found → `Confirmed`, none found → `MarkedDoneLooksMissing`.
/// Todo-marked: every ref found and a git subject names the item → `MarkedTodoLooksDone`.
#[must_use]
pub fn reconcile_item(
    status: ImportStatus,
    title: &str,
    (paths, symbols, keys): (&[String], &[String], &[String]),
    evidence: &Evidence,
) -> Reconciliation {
    let present = paths.iter().filter(|p| evidence.has_path(p)).count()
        + symbols
            .iter()
            .filter(|s| evidence.symbols.contains(*s))
            .count();
    let total = paths.len() + symbols.len();
    let missing = total - present;
    let mentioned = evidence.mentions(title, keys);
    match status {
        ImportStatus::Done if total == 0 => {
            if mentioned {
                Reconciliation::Confirmed
            } else {
                Reconciliation::Unknown
            }
        }
        ImportStatus::Done if present == 0 => Reconciliation::MarkedDoneLooksMissing,
        ImportStatus::Done if missing == 0 || mentioned => Reconciliation::Confirmed,
        ImportStatus::Todo if total > 0 && missing == 0 && mentioned => {
            Reconciliation::MarkedTodoLooksDone
        }
        ImportStatus::Todo if total > 0 && present == 0 => Reconciliation::Confirmed,
        _ => Reconciliation::Unknown,
    }
}

/// Verdict of a parsed task.
#[must_use]
pub fn reconcile_import_task(task: &ImportTask, evidence: &Evidence) -> Reconciliation {
    reconcile_item(
        task.status,
        &task.title,
        (&task.paths, &task.symbols, &task.keys),
        evidence,
    )
}

/// Verdict of a stored task, re-reading its refs from the spec text written by [`task_spec_text`].
#[must_use]
pub fn reconcile_spec(
    status: ImportStatus,
    title: &str,
    spec: &str,
    evidence: &Evidence,
) -> Reconciliation {
    let refs = parse_refs(&format!("{title}\n{spec}"));
    reconcile_item(
        status,
        title,
        (&refs.paths, &refs.symbols, &refs.keys),
        evidence,
    )
}

/// Worst verdict of a group: any mismatch wins, then `Confirmed`, else `Unknown`; `None` if empty.
#[must_use]
pub fn worst_verdict(verdicts: impl IntoIterator<Item = Reconciliation>) -> Option<Reconciliation> {
    let mut best: Option<Reconciliation> = None;
    for v in verdicts {
        let rank = |r: Reconciliation| match r {
            Reconciliation::MarkedDoneLooksMissing => 3,
            Reconciliation::MarkedTodoLooksDone => 2,
            Reconciliation::Confirmed => 1,
            Reconciliation::Unknown => 0,
        };
        if best.is_none_or(|b| rank(v) > rank(b)) {
            best = Some(v);
        }
    }
    best
}

/// Spec text stored on an imported task: the spec, then the refs in backticks so
/// [`reconcile_spec`] can read them back, then the source.
#[must_use]
pub fn task_spec_text(task: &ImportTask) -> String {
    let mut out = task.spec.clone();
    let mut refs: Vec<String> = task.paths.iter().map(|p| format!("`{p}`")).collect();
    refs.extend(task.symbols.iter().map(|s| format!("`{s}`")));
    refs.extend(task.keys.iter().cloned());
    if !refs.is_empty() {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str("Refs: ");
        out.push_str(&refs.join(" "));
    }
    out
}

use std::fmt::Write as _;

use super::*;
use crate::plan::PlanNodeKind;

const PLAN: &str = "\
# Example Product

## Phase 1 — Foundations ✅

- [ ] Set up storage — see `crates/example-store/src/lib.rs`
- [x] Wire events (ABC-12)

## Phase 2 — Features

### Search module

Plain intro text.

- [x] Index files `src/index.rs`
  - extra detail line
- [~] Ranking (WIP) uses `rank_symbols()`
- [ ] Highlight results

#### Query parser

- Not a task, just a note

```
- [ ] inside a fence is ignored
```

## Phase 3 complete

### Work items

- Docs
";

fn parsed() -> ParsedPlan {
    parse_plan(&[("docs/PLAN.md".to_owned(), PLAN.to_owned())])
}

#[test]
fn phases_and_nodes() {
    let plan = parsed();
    let phases: Vec<_> = plan
        .phases
        .iter()
        .map(|p| (p.number, p.name.as_str()))
        .collect();
    assert_eq!(
        phases,
        vec![(1, "Foundations"), (2, "Features"), (3, "Phase 3")]
    );
    let kinds: Vec<_> = plan
        .nodes
        .iter()
        .map(|n| (n.kind, n.title.as_str()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (PlanNodeKind::Area, "Example Product"),
            (PlanNodeKind::Module, "Search module"),
            (PlanNodeKind::Feature, "Query parser"),
            (PlanNodeKind::Module, "Work items"),
        ]
    );
    assert_eq!(plan.nodes[1].parent, Some(0));
    assert_eq!(plan.nodes[2].parent, Some(1));
    assert_eq!(plan.nodes[1].description, "Plain intro text.");
}

#[test]
fn statuses_and_phase_header() {
    let plan = parsed();
    let got: Vec<_> = plan
        .tasks
        .iter()
        .map(|t| (t.title.as_str(), t.status, t.phase))
        .collect();
    assert_eq!(got[0], ("Set up storage", ImportStatus::Todo, Some(1)));
    assert_eq!(
        got[1],
        ("Wire events (ABC-12)", ImportStatus::Done, Some(1))
    );
    assert_eq!(got[2].1, ImportStatus::Done);
    assert_eq!(got[3].1, ImportStatus::InProgress);
    assert_eq!(got[4], ("Highlight results", ImportStatus::Todo, Some(2)));
    assert_eq!(got[5], ("Docs", ImportStatus::Done, Some(3)));
    assert!(plan.tasks[5].implied && !plan.tasks[0].implied);
    assert_eq!(plan.tasks.len(), 6);
}

#[test]
fn refs_and_continuations() {
    let plan = parsed();
    assert_eq!(plan.tasks[0].paths, vec!["crates/example-store/src/lib.rs"]);
    assert_eq!(plan.tasks[1].keys, vec!["ABC-12"]);
    assert_eq!(plan.tasks[2].paths, vec!["src/index.rs"]);
    assert_eq!(plan.tasks[2].spec, "extra detail line");
    assert_eq!(plan.tasks[3].symbols, vec!["rank_symbols"]);
    assert_eq!(plan.tasks[0].source.file, "docs/PLAN.md");
    assert_eq!(plan.tasks[0].source.line, 5);
}

#[test]
fn bullets_outside_task_sections_become_description() {
    let plan = parsed();
    assert_eq!(plan.nodes[2].description, "- Not a task, just a note");
}

#[test]
fn explicit_mark_beats_header_and_unsafe_paths_dropped() {
    let md = "## Phase 1 complete\n- [ ] Open item `../secret.txt` `/etc/passwd` `ok/file.rs`\n";
    let plan = parse_plan(&[("a.md".to_owned(), md.to_owned())]);
    assert_eq!(plan.tasks[0].status, ImportStatus::Todo);
    assert_eq!(plan.tasks[0].paths, vec!["ok/file.rs"]);
}

#[test]
fn file_without_heading_gets_stem_area_and_caps_warn() {
    let mut md = String::new();
    for i in 0..(MAX_IMPORT_TASKS + 5) {
        writeln!(md, "- [ ] item {i}").expect("write");
    }
    let plan = parse_plan(&[("notes/ideas.md".to_owned(), md)]);
    assert_eq!(plan.nodes[0].title, "ideas");
    assert_eq!(plan.tasks.len(), MAX_IMPORT_TASKS);
    assert_eq!(plan.warnings.len(), 1);
}

#[test]
fn deterministic() {
    assert_eq!(parsed(), parsed());
}

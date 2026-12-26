use std::fmt::Write as _;

use super::*;
use crate::plan::{PlanNodeKind, SourceRef};

fn one(md: &str, hints: &ParseHints) -> ParsedPlan {
    parse_plan_with(&[("docs/PLAN.md".to_owned(), md.to_owned())], hints)
}

#[test]
fn hints_change_phase_mapping() {
    let md = "# Plan\n\n## Stage A\n- [ ] one\n\n## Stage B\n- [x] two\n";
    let auto = one(md, &ParseHints::default());
    assert_eq!(auto.phases.len(), 0);
    let by_level = one(
        md,
        &ParseHints {
            phase_level: Some(2),
            ..ParseHints::default()
        },
    );
    let names: Vec<_> = by_level
        .phases
        .iter()
        .map(|p| (p.number, p.name.as_str()))
        .collect();
    assert_eq!(names, vec![(1, "Stage A"), (2, "Stage B")]);
    assert_eq!(by_level.tasks[1].phase, Some(2));
    let by_text = one(
        md,
        &ParseHints {
            phase_pattern: Some("stage b".to_owned()),
            ..ParseHints::default()
        },
    );
    assert_eq!(by_text.phases.len(), 1);
    assert_eq!(by_text.tasks[0].phase, None);
}

#[test]
fn hints_levels_words_and_ignores() {
    let md = "## Alpha\n### Beta\n- [ ] keep (shipped-ish)\n- ready item (OK)\n\n## Internal notes\n- [ ] secret task\n";
    let hints = ParseHints {
        area_level: Some(2),
        module_level: Some(3),
        done_words: vec!["OK".to_owned()],
        ignore_sections: vec!["internal".to_owned()],
        ..ParseHints::default()
    };
    let plan = one(md, &hints);
    let kinds: Vec<_> = plan.nodes.iter().map(|n| n.kind).collect();
    assert_eq!(kinds, vec![PlanNodeKind::Area, PlanNodeKind::Module]);
    assert_eq!(plan.tasks.len(), 2, "ignored section dropped");
    assert_eq!(plan.tasks[1].status, ImportStatus::Done);
    let skipped = parse_plan_with(
        &[("docs/PLAN.md".to_owned(), md.to_owned())],
        &ParseHints {
            ignore_files: vec!["docs/".to_owned()],
            ..ParseHints::default()
        },
    );
    assert!(skipped.tasks.is_empty() && skipped.warnings.len() == 1);
}

fn entry(title: &str, status: Option<&str>) -> OutlineEntry {
    OutlineEntry {
        title: title.to_owned(),
        status: status.map(str::to_owned),
        ..OutlineEntry::default()
    }
}

#[test]
fn outline_converts_to_plan() {
    let area = OutlineEntry {
        children: vec![entry("Task a", Some("done")), entry("Task b", None)],
        source: Some(SourceRef {
            file: "docs/PLAN.md".to_owned(),
            line: 7,
        }),
        ..entry("Area", None)
    };
    let outline = Outline {
        phases: vec![OutlinePhase {
            name: "First".to_owned(),
            entries: vec![area],
            ..OutlinePhase::default()
        }],
        entries: vec![entry("Loose", Some("in_progress"))],
    };
    let plan = outline_to_plan(&outline).unwrap();
    assert_eq!(plan.phases[0].number, 1);
    assert_eq!(plan.nodes.len(), 1);
    assert_eq!(plan.nodes[0].kind, PlanNodeKind::Area);
    assert_eq!(plan.tasks.len(), 3);
    assert_eq!(plan.tasks[0].node, Some(0));
    assert_eq!(plan.tasks[0].phase, Some(1));
    assert!(plan.tasks[1].implied);
    assert_eq!(plan.tasks[2].status, ImportStatus::InProgress);
    assert_eq!(plan.tasks[2].phase, None);
}

fn refused(outline: &Outline) -> String {
    outline_to_plan(outline).unwrap_err().0
}

#[test]
fn outline_validation() {
    let wrap = |e: OutlineEntry| Outline {
        entries: vec![e],
        ..Outline::default()
    };
    assert!(refused(&wrap(entry("x", Some("finished-ish")))).contains("unknown status"));
    assert!(refused(&wrap(entry("", None))).contains("title"));
    for bad in [
        "/etc/plan.md",
        "../plan.md",
        ".env.md",
        "dir/.env",
        "notes.rs",
        "a\\..\\b.md",
    ] {
        let e = OutlineEntry {
            source: Some(SourceRef {
                file: bad.to_owned(),
                line: 1,
            }),
            ..entry("x", None)
        };
        assert!(refused(&wrap(e)).contains("source"), "{bad}");
    }
    let e = OutlineEntry {
        paths: vec!["../x".to_owned()],
        ..entry("x", None)
    };
    assert!(refused(&wrap(e)).contains("bad path"));
    let phase = |n| OutlinePhase {
        number: Some(n),
        name: "P".to_owned(),
        ..OutlinePhase::default()
    };
    let dup = Outline {
        phases: vec![phase(1), phase(1)],
        ..Outline::default()
    };
    assert!(refused(&dup).contains("twice"));
    let mut deep = entry("leaf", None);
    for _ in 0..8 {
        deep = OutlineEntry {
            children: vec![deep],
            ..entry("n", None)
        };
    }
    assert!(refused(&wrap(deep)).contains("deeper"));
}

#[test]
fn preview_is_bounded() {
    let mut md = String::new();
    for p in 1..=300 {
        writeln!(md, "## Phase {p} — Name {p}").expect("write");
        for i in 0..7 {
            writeln!(md, "- [ ] a fairly long item title number {i} in phase {p}").expect("write");
        }
    }
    let plan = parse_plan(&[("docs/BIG.md".to_owned(), md)]);
    let text = plan.preview();
    assert!(
        text.lines().count() <= 140,
        "{} lines",
        text.lines().count()
    );
    assert!(text.len() <= 12_000, "{} bytes", text.len());
    assert!(text.contains("more groups"));
}

#[test]
fn preview_warns() {
    let plan = parse_plan(&[("a.md".to_owned(), "# T\n- [ ] x\n".to_owned())]);
    let text = plan.preview();
    assert!(text.contains("no phases found"));
    let none = parse_plan(&[("a.md".to_owned(), "just prose\n".to_owned())]);
    assert!(none.preview().contains("no tasks found"));
    let implied = one("# T\n## Work items\n- one\n- two\n", &ParseHints::default());
    assert!(implied.preview().contains("no explicit status"));
}

#[test]
fn tracker_keys_are_generic_and_not_glued() {
    let keys = |line: &str| refs::parse_refs(line).keys;
    assert_eq!(
        keys("- [ ] Login (AUTH-7) and ORG-123, P2-14, #9"),
        ["AUTH-7", "ORG-123", "P2-14", "#9"]
    );
    assert_eq!(keys("see xABC-12 and ABCDEFGHIJK-1"), Vec::<String>::new());
    // Accepted on purpose: only matters when a commit subject names it too.
    assert_eq!(keys("encoding UTF-8"), ["UTF-8"]);
}

use super::*;
use crate::plan::Reconciliation as R;

fn evidence() -> Evidence {
    Evidence::new(
        ["crates/example-store/src/lib.rs", "src/index.rs"].map(str::to_owned),
        ["rank_symbols".to_owned()],
        [
            "feat: wire events (ABC-12)".to_owned(),
            "Add search ranking pipeline".to_owned(),
        ],
    )
}

fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn check(status: ImportStatus, title: &str, p: &[&str], s: &[&str], k: &[&str]) -> R {
    reconcile_item(status, title, (&v(p), &v(s), &v(k)), &evidence())
}

#[test]
fn done_items() {
    assert_eq!(
        check(ImportStatus::Done, "Store", &["src/index.rs"], &[], &[]),
        R::Confirmed
    );
    assert_eq!(
        check(
            ImportStatus::Done,
            "Dir",
            &["crates/example-store"],
            &[],
            &[]
        ),
        R::Confirmed
    );
    assert_eq!(
        check(
            ImportStatus::Done,
            "Gone",
            &["src/missing.rs"],
            &["nothing_here"],
            &[]
        ),
        R::MarkedDoneLooksMissing
    );
    assert_eq!(
        check(ImportStatus::Done, "Events", &[], &[], &["ABC-12"]),
        R::Confirmed
    );
    assert_eq!(
        check(ImportStatus::Done, "No refs at all", &[], &[], &[]),
        R::Unknown
    );
    assert_eq!(
        check(
            ImportStatus::Done,
            "Part",
            &["src/index.rs", "src/gone.rs"],
            &[],
            &[]
        ),
        R::Unknown
    );
}

#[test]
fn todo_items() {
    assert_eq!(
        check(
            ImportStatus::Todo,
            "Search ranking pipeline",
            &[],
            &["rank_symbols"],
            &[]
        ),
        R::MarkedTodoLooksDone
    );
    assert_eq!(
        check(ImportStatus::Todo, "Other", &["src/new.rs"], &[], &[]),
        R::Confirmed
    );
    assert_eq!(
        check(
            ImportStatus::Todo,
            "Exists only",
            &["src/index.rs"],
            &[],
            &[]
        ),
        R::Unknown
    );
    assert_eq!(
        check(
            ImportStatus::InProgress,
            "Wip",
            &["src/index.rs"],
            &[],
            &["ABC-12"]
        ),
        R::Unknown
    );
}

#[test]
fn key_is_not_a_prefix_match() {
    assert_eq!(
        check(ImportStatus::Done, "Short", &[], &[], &["ABC-1"]),
        R::Unknown
    );
}

#[test]
fn worst_and_spec_round_trip() {
    assert_eq!(worst_verdict([]), None);
    assert_eq!(
        worst_verdict([R::Unknown, R::Confirmed]),
        Some(R::Confirmed)
    );
    assert_eq!(
        worst_verdict([
            R::Confirmed,
            R::MarkedTodoLooksDone,
            R::MarkedDoneLooksMissing
        ]),
        Some(R::MarkedDoneLooksMissing)
    );
    let plan = parse_plan(&[(
        "a.md".to_owned(),
        "## Work\n- [x] Index `src/index.rs` uses `rank_symbols` (ABC-12)\n".to_owned(),
    )]);
    let spec = task_spec_text(&plan.tasks[0]);
    let got = reconcile_spec(ImportStatus::Done, &plan.tasks[0].title, &spec, &evidence());
    assert_eq!(got, R::Confirmed);
    assert_eq!(got, reconcile_import_task(&plan.tasks[0], &evidence()));
}

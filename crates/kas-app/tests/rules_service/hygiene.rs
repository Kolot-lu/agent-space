//! Duplicate, conflict and stale-rule service checks.

use super::support::{
    activate, fx, glob, input, propose, question_bodies, save_node, tracked_file,
};
use kas_app::ports::PlanRepo;
use kas_domain::{
    MemoryRecordId, PlanNodeKind, RecordStatus, RuleIssueKind, RuleScope, RuleTarget, StaleReason,
};
use std::time::Duration;

const NINE_WEEKS: Duration = Duration::from_hours(9 * 7 * 24);

#[tokio::test]
async fn proposing_a_near_copy_lists_one_duplicate_in_the_question() {
    let fx = fx().await;
    activate(&fx, "Always run clippy before commit", RuleScope::Project).await;
    propose(&fx, "Always run clippy before a commit", RuleScope::Project).await;
    let last = last_question(&fx).await;
    assert!(
        last.contains("possible duplicate of \"Always run clippy before commit\""),
        "{last}"
    );
    assert_eq!(last.matches("possible duplicate").count(), 1, "{last}");
}

#[tokio::test]
async fn proposing_a_contradicting_rule_lists_a_conflict() {
    let fx = fx().await;
    activate(&fx, "Use squash merges", RuleScope::Project).await;
    propose(&fx, "Never use squash merges", RuleScope::Project).await;
    let last = last_question(&fx).await;
    assert!(
        last.contains("possible conflict with \"Use squash merges\""),
        "{last}"
    );
}

async fn last_question(fx: &super::support::Fx) -> String {
    question_bodies(fx).await.last().cloned().expect("question")
}

#[tokio::test]
async fn check_exclude_skips_the_rule_itself() {
    let fx = fx().await;
    let active = activate(&fx, "Always run clippy before commit", RuleScope::Project).await;
    let proposed = propose(&fx, "Always run clippy before a commit", RuleScope::Project).await;
    let candidate = input(
        "Always run clippy before a commit",
        "Always run clippy before a commit",
        RuleScope::Project,
    );
    let skipped = fx
        .rules
        .check(fx.project, &candidate, Some(proposed.record.id()))
        .await
        .expect("check");
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].other, active.record.id());
    let all = fx
        .rules
        .check(fx.project, &candidate, None)
        .await
        .expect("all");
    assert_eq!(all.len(), 2);
}

#[tokio::test]
async fn check_caps_at_five_and_lists_conflicts_first() {
    let fx = fx().await;
    for index in 0..6 {
        fx.rules
            .add_by_user(
                fx.project,
                input(
                    &format!("Use squash merges variant {index}"),
                    "Use squash merges",
                    RuleScope::Project,
                ),
            )
            .await
            .expect("add");
    }
    fx.rules
        .add_by_user(
            fx.project,
            input(
                "Never use squash merges",
                "Never use squash merges",
                RuleScope::Project,
            ),
        )
        .await
        .expect("conflict");
    let issues = fx
        .rules
        .check(
            fx.project,
            &input(
                "Use squash merges please",
                "Use squash merges please",
                RuleScope::Project,
            ),
            None,
        )
        .await
        .expect("check");
    assert_eq!(issues.len(), 5);
    assert_eq!(issues[0].kind, RuleIssueKind::Conflict);
}

#[tokio::test]
async fn stale_lists_unmatched_dead_glob_and_missing_module() {
    let fx = fx().await;
    fx.files.set_tracked(vec![tracked_file("src/lib.rs")]);
    let matched = activate(&fx, "Matched recently", RuleScope::Project).await;
    fx.rules
        .for_target(
            fx.project,
            &RuleTarget {
                role: None,
                nodes: Vec::new(),
                files: Vec::new(),
            },
        )
        .await
        .expect("match");
    let dead = activate(&fx, "Dead glob", glob("nope/**")).await;
    let node = save_node(&fx, None, PlanNodeKind::Product, "Gone").await;
    let missing = activate(&fx, "Missing module", RuleScope::Module(node.id())).await;
    let proposed = propose(&fx, "Still waiting", RuleScope::Project).await;
    fx.plans
        .delete_nodes(fx.project, &[node.id()])
        .await
        .expect("delete");
    fx.clock.advance(NINE_WEEKS);
    let fresh = activate(&fx, "Fresh project rule", RuleScope::Project).await;
    let stale = fx.rules.stale(fx.project).await.expect("stale");
    let ids: Vec<MemoryRecordId> = stale.iter().map(|rule| rule.id).collect();
    assert!(!ids.contains(&fresh.record.id()), "{stale:?}");
    assert!(!ids.contains(&proposed.record.id()), "{stale:?}");
    let matched_row = stale
        .iter()
        .find(|rule| rule.id == matched.record.id())
        .expect("matched");
    assert!(
        matched_row
            .reasons
            .contains(&StaleReason::Unmatched { weeks: 9 }),
        "{matched_row:?}"
    );
    let dead_row = stale
        .iter()
        .find(|rule| rule.id == dead.record.id())
        .expect("dead");
    assert!(
        dead_row
            .reasons
            .iter()
            .any(|reason| matches!(reason, StaleReason::DeadGlob(pattern) if pattern == "nope/**")),
        "{dead_row:?}"
    );
    let missing_row = stale
        .iter()
        .find(|rule| rule.id == missing.record.id())
        .expect("missing");
    assert!(
        missing_row
            .reasons
            .contains(&StaleReason::MissingModule(node.id())),
        "{missing_row:?}"
    );
    assert_eq!(proposed.record.status(), RecordStatus::Proposed);
}

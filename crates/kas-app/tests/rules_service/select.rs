//! Bulk review by selector: matching, selector plus id decisions, and failures.

use super::support::{Fx, fx, input, propose};
use kas_app::{AppError, RuleDecision, RuleReview, RuleSelection, RuleSelector};
use kas_domain::{MemoryRecordId, RecordStatus, RuleScope, RuleSource, Sender};

async fn import(fx: &Fx, title: &str, scope: RuleScope, tag: Option<&str>) -> MemoryRecordId {
    let mut rule = input(title, title, scope);
    rule.tags = tag.map(str::to_owned).into_iter().collect();
    fx.rules
        .propose(fx.project, Sender::System, RuleSource::Import, rule)
        .await
        .expect("import")
        .record
        .id()
}

async fn status(fx: &Fx, id: MemoryRecordId) -> RecordStatus {
    fx.rules
        .get(fx.project, id)
        .await
        .expect("rule")
        .record
        .status()
}

fn select(selector: RuleSelector, decision: RuleDecision) -> RuleSelection {
    RuleSelection {
        selector,
        decision,
        reason: Some("bulk".into()),
    }
}

fn imported() -> RuleSelector {
    RuleSelector {
        source: Some(RuleSource::Import),
        ..RuleSelector::default()
    }
}

#[tokio::test]
async fn source_selector_rejects_only_imported_proposals() {
    let fx = fx().await;
    let first = import(&fx, "Imported one", RuleScope::Project, None).await;
    let second = import(&fx, "Imported two", RuleScope::Project, None).await;
    let agent = propose(&fx, "Agent rule", RuleScope::Project).await;
    let results = fx
        .rules
        .review_selected(
            fx.project,
            vec![select(imported(), RuleDecision::Reject)],
            Vec::new(),
        )
        .await
        .expect("review");
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|result| result.title.is_ok()));
    assert_eq!(status(&fx, first).await, RecordStatus::Retired);
    assert_eq!(status(&fx, second).await, RecordStatus::Retired);
    assert_eq!(status(&fx, agent.record.id()).await, RecordStatus::Proposed);
}

#[tokio::test]
async fn tag_and_scope_narrow_the_selector() {
    let fx = fx().await;
    let lint = import(&fx, "Lint rule", RuleScope::Project, Some("lint")).await;
    let other_tag = import(&fx, "Style rule", RuleScope::Project, Some("style")).await;
    let role = RuleScope::Role(kas_domain::RoleName::new("core").expect("role"));
    let scoped = import(&fx, "Core lint rule", role.clone(), Some("lint")).await;
    let by_tag = RuleSelector {
        tag: Some("lint".into()),
        scope: Some(RuleScope::Project),
        ..RuleSelector::default()
    };
    fx.rules
        .review_selected(
            fx.project,
            vec![select(by_tag, RuleDecision::Approve)],
            Vec::new(),
        )
        .await
        .expect("review");
    assert_eq!(status(&fx, lint).await, RecordStatus::Active);
    assert_eq!(status(&fx, other_tag).await, RecordStatus::Proposed);
    assert_eq!(status(&fx, scoped).await, RecordStatus::Proposed);
}

#[tokio::test]
async fn explicit_decisions_override_the_selector() {
    let fx = fx().await;
    let keep = import(&fx, "Keep this one", RuleScope::Project, None).await;
    let drop = import(&fx, "Drop this one", RuleScope::Project, None).await;
    let all = RuleSelector {
        all: true,
        ..RuleSelector::default()
    };
    let results = fx
        .rules
        .review_selected(
            fx.project,
            vec![select(all, RuleDecision::Reject)],
            vec![RuleReview {
                rule: keep,
                decision: RuleDecision::Approve,
                reason: Some("needed".into()),
            }],
        )
        .await
        .expect("review");
    assert_eq!(results.len(), 2, "one decision per rule");
    assert_eq!(status(&fx, keep).await, RecordStatus::Active);
    assert_eq!(status(&fx, drop).await, RecordStatus::Retired);
}

#[tokio::test]
async fn a_foreign_id_fails_alone_and_the_rest_apply() {
    let fx = fx().await;
    let id = import(&fx, "Imported one", RuleScope::Project, None).await;
    let foreign = MemoryRecordId::from_uuid(uuid::Uuid::from_u128(0x99));
    let results = fx
        .rules
        .review_selected(
            fx.project,
            vec![select(imported(), RuleDecision::Reject)],
            vec![RuleReview {
                rule: foreign,
                decision: RuleDecision::Approve,
                reason: None,
            }],
        )
        .await
        .expect("review");
    let failed: Vec<_> = results.iter().filter(|r| r.title.is_err()).collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].review.rule, foreign);
    assert_eq!(status(&fx, id).await, RecordStatus::Retired);
}

#[tokio::test]
async fn empty_selector_and_empty_match_are_refused() {
    let fx = fx().await;
    import(&fx, "Imported one", RuleScope::Project, None).await;
    let empty = fx
        .rules
        .review_selected(
            fx.project,
            vec![select(RuleSelector::default(), RuleDecision::Reject)],
            Vec::new(),
        )
        .await;
    assert!(matches!(empty, Err(AppError::Validation(_))), "{empty:?}");
    let agent_only = RuleSelector {
        source: Some(RuleSource::Agent),
        ..RuleSelector::default()
    };
    let none = fx
        .rules
        .review_selected(
            fx.project,
            vec![select(agent_only, RuleDecision::Reject)],
            Vec::new(),
        )
        .await;
    assert!(matches!(none, Err(AppError::Validation(_))), "{none:?}");
}

#[tokio::test]
async fn undo_restores_a_batch_and_skips_rules_changed_since() {
    let fx = fx().await;
    let rejected = import(&fx, "Rejected one", RuleScope::Project, None).await;
    let changed = import(&fx, "Rejected then restored", RuleScope::Project, None).await;
    let approved = import(&fx, "Approved one", RuleScope::Project, Some("keep")).await;
    let keep = RuleSelector {
        tag: Some("keep".into()),
        ..RuleSelector::default()
    };
    let results = fx
        .rules
        .review_selected(
            fx.project,
            vec![
                select(keep, RuleDecision::Approve),
                select(imported(), RuleDecision::Reject),
            ],
            vec![RuleReview {
                rule: approved,
                decision: RuleDecision::Approve,
                reason: None,
            }],
        )
        .await
        .expect("review");
    let batch = results[0].batch.clone();
    fx.rules
        .restore(fx.project, changed)
        .await
        .expect("restore");
    let last = fx
        .rules
        .last_batch(fx.project)
        .await
        .expect("last")
        .expect("batch");
    assert_eq!(
        (last.id.as_str(), last.approved, last.rejected),
        (batch.as_str(), 1, 2)
    );
    assert_eq!(last.undoable, 2);

    let undone = fx.rules.undo_batch(fx.project, &batch).await.expect("undo");
    assert_eq!((undone.restored, undone.skipped), (2, 1));
    assert_eq!(status(&fx, rejected).await, RecordStatus::Proposed);
    assert_eq!(status(&fx, approved).await, RecordStatus::Proposed);
    assert_eq!(status(&fx, changed).await, RecordStatus::Proposed);
    assert!(
        fx.rules
            .last_batch(fx.project)
            .await
            .expect("last")
            .is_none()
    );
    let again = fx
        .rules
        .undo_batch(fx.project, &batch)
        .await
        .expect("again");
    assert_eq!((again.restored, again.skipped), (0, 3));
}

#[tokio::test]
async fn undo_of_an_unknown_batch_is_not_found() {
    let fx = fx().await;
    let result = fx.rules.undo_batch(fx.project, "missing").await;
    assert!(
        matches!(result, Err(AppError::NotFound { .. })),
        "{result:?}"
    );
}

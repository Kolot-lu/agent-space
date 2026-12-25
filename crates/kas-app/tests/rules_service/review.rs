//! Proposal messages with targets, the shared import note, coordinator review and restore.

use super::support::{Fx, activate, fx, input, propose};
use kas_app::{AppError, RuleDecision, RuleReview};
use kas_domain::{
    MemoryRecordId, Message, MessageKind, MessageTarget, RecordStatus, RuleScope, RuleSource,
    Sender,
};

async fn messages(fx: &Fx) -> Vec<Message> {
    fx.deps
        .messages
        .list_by_project(fx.project, 100)
        .await
        .expect("messages")
}

async fn propose_import(fx: &Fx, title: &str) -> MemoryRecordId {
    fx.rules
        .propose(
            fx.project,
            Sender::System,
            RuleSource::Import,
            input(title, title, RuleScope::Project),
        )
        .await
        .expect("import")
        .record
        .id()
}

fn review(rule: MemoryRecordId, decision: RuleDecision, reason: &str) -> RuleReview {
    RuleReview {
        rule,
        decision,
        reason: Some(reason.into()),
    }
}

#[tokio::test]
async fn agent_proposal_question_targets_the_rule() {
    let fx = fx().await;
    let view = propose(&fx, "Keep handlers thin", RuleScope::Project).await;
    let listed = messages(&fx).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].kind(), MessageKind::Question);
    assert_eq!(
        listed[0].target(),
        Some(MessageTarget::Rule {
            id: view.record.id()
        })
    );
}

#[tokio::test]
async fn imported_proposals_share_one_note_with_the_count() {
    let fx = fx().await;
    for title in [
        "Imported rule one",
        "Imported rule two",
        "Imported rule three",
    ] {
        propose_import(&fx, title).await;
    }
    let listed = messages(&fx).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    let note = &listed[0];
    assert_eq!(note.kind(), MessageKind::Note);
    assert_eq!(note.target(), Some(MessageTarget::RuleProposals));
    assert!(
        note.body().starts_with("3 imported rule proposals wait"),
        "{}",
        note.body()
    );
}

#[tokio::test]
async fn coordinator_review_applies_decisions_and_keeps_going_after_a_failure() {
    let fx = fx().await;
    let keep = propose(&fx, "Keep handlers thin", RuleScope::Project).await;
    let drop = propose(&fx, "Use tabs everywhere", RuleScope::Project).await;
    let active = activate(&fx, "Already active rule", RuleScope::Project).await;
    let results = fx
        .rules
        .review_proposals(
            fx.project,
            vec![
                review(keep.record.id(), RuleDecision::Approve, "matches the code"),
                review(active.record.id(), RuleDecision::Reject, "late"),
                review(
                    drop.record.id(),
                    RuleDecision::Reject,
                    "contradicts rustfmt",
                ),
            ],
        )
        .await
        .expect("review");
    assert_eq!(results[0].title.as_deref(), Ok("Keep handlers thin"));
    assert!(results[1].title.is_err(), "{results:?}");
    assert_eq!(
        results[2].feed_line().as_deref(),
        Some("Coordinator rejected rule \"Use tabs everywhere\": contradicts rustfmt")
    );
    assert_eq!(results[1].feed_line(), None);
    let listed = fx
        .rules
        .list(
            fx.project,
            kas_app::RuleFilter {
                statuses: vec![RecordStatus::Retired],
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("retired");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].record.id(), drop.record.id());
    let question = messages(&fx)
        .await
        .into_iter()
        .find(|message| {
            message.target()
                == Some(MessageTarget::Rule {
                    id: drop.record.id(),
                })
        })
        .expect("question");
    assert!(
        question
            .body()
            .ends_with("Coordinator rejected rule \"Use tabs everywhere\": contradicts rustfmt"),
        "{}",
        question.body()
    );
}

#[tokio::test]
async fn review_rejects_an_empty_batch_and_rules_of_another_project() {
    let fx = fx().await;
    let empty = fx.rules.review_proposals(fx.project, Vec::new()).await;
    assert!(matches!(empty, Err(AppError::Validation(_))), "{empty:?}");
    let foreign = MemoryRecordId::from_uuid(fx.deps.ids.next_uuid());
    let results = fx
        .rules
        .review_proposals(
            fx.project,
            vec![review(foreign, RuleDecision::Approve, "x")],
        )
        .await
        .expect("review");
    assert!(results[0].title.is_err());
}

#[tokio::test]
async fn restore_puts_rejected_and_retired_rules_back_to_proposed() {
    let fx = fx().await;
    let rejected = propose(&fx, "Rejected rule text", RuleScope::Project).await;
    fx.rules
        .reject(fx.project, rejected.record.id(), None)
        .await
        .expect("reject");
    let restored = fx
        .rules
        .restore(fx.project, rejected.record.id())
        .await
        .expect("restore");
    assert_eq!(restored.record.status(), RecordStatus::Proposed);

    let retired = activate(&fx, "Approved then retired", RuleScope::Project).await;
    fx.rules
        .retire(fx.project, retired.record.id(), None)
        .await
        .expect("retire");
    let back = fx
        .rules
        .restore(fx.project, retired.record.id())
        .await
        .expect("restore retired");
    assert_eq!(back.record.status(), RecordStatus::Proposed);

    let again = fx.rules.restore(fx.project, back.record.id()).await;
    assert!(matches!(again, Err(AppError::Domain(_))), "{again:?}");
}

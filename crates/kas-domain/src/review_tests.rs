use super::*;
use crate::{
    AutonomyMode, AutonomyPolicy, Budget, FindingSeverity, ModelChoice, ProviderId, ReviewFinding,
    ReviewId, suggest_reviewer,
};
use uuid::Uuid;

fn sample_ids() -> (ReviewId, ProjectId, TaskId, AgentId) {
    (
        ReviewId::from_uuid(Uuid::from_u128(1)),
        ProjectId::from_uuid(Uuid::from_u128(2)),
        TaskId::from_uuid(Uuid::from_u128(3)),
        AgentId::from_uuid(Uuid::from_u128(4)),
    )
}

fn pending() -> TaskReviewRecord {
    let (id, project, task, author) = sample_ids();
    TaskReviewRecord::new(id, project, task, author, OffsetDateTime::UNIX_EPOCH)
}

fn finding(text: &str) -> ReviewFinding {
    ReviewFinding::new(FindingSeverity::Minor, None, None, text).expect("finding")
}

#[test]
fn transitions_pending_running_done() {
    let mut record = pending();
    let reviewer = AgentId::from_uuid(Uuid::from_u128(5));
    record.start(reviewer).expect("start");
    assert!(matches!(record.state(), ReviewState::Running { .. }));
    record
        .complete(
            ReviewVerdict::Approve,
            "looks good",
            vec![finding("nit")],
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("complete");
    assert!(matches!(
        record.state(),
        ReviewState::Done {
            verdict: ReviewVerdict::Approve
        }
    ));
}

#[test]
fn cancel_from_pending_or_running() {
    let mut pending_record = pending();
    pending_record
        .cancel(OffsetDateTime::UNIX_EPOCH)
        .expect("cancel pending");
    let mut running = pending();
    running
        .start(AgentId::from_uuid(Uuid::from_u128(5)))
        .expect("start");
    running
        .cancel(OffsetDateTime::UNIX_EPOCH)
        .expect("cancel running");
}

#[test]
fn invalid_transitions_are_rejected() {
    let mut record = pending();
    assert!(
        record
            .complete(
                ReviewVerdict::Approve,
                "x",
                Vec::new(),
                OffsetDateTime::UNIX_EPOCH
            )
            .is_err()
    );
    assert!(record.requeue().is_err());
    record
        .start(AgentId::from_uuid(Uuid::from_u128(5)))
        .expect("start");
    assert!(
        record
            .start(AgentId::from_uuid(Uuid::from_u128(6)))
            .is_err()
    );
    record
        .complete(
            ReviewVerdict::RequestChanges,
            "fix",
            Vec::new(),
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("done");
    assert!(record.cancel(OffsetDateTime::UNIX_EPOCH).is_err());
}

#[test]
fn limits_reject_empty_and_oversized_text() {
    assert!(ReviewFinding::new(FindingSeverity::Nit, None, None, "  ").is_err());
    assert!(ReviewFinding::new(FindingSeverity::Nit, None, None, &"x".repeat(1001)).is_err());
    let mut record = pending();
    record
        .start(AgentId::from_uuid(Uuid::from_u128(5)))
        .expect("start");
    assert!(
        record
            .complete(
                ReviewVerdict::Approve,
                &"s".repeat(2001),
                Vec::new(),
                OffsetDateTime::UNIX_EPOCH
            )
            .is_err()
    );
    let findings = (0..51).map(|_| finding("ok")).collect();
    assert!(
        record
            .complete(
                ReviewVerdict::Approve,
                "ok",
                findings,
                OffsetDateTime::UNIX_EPOCH
            )
            .is_err()
    );
}

#[test]
fn suggest_reviewer_prefers_a_different_provider() {
    let author = ProviderId::new("claude").expect("provider");
    let same = ModelChoice {
        provider: ProviderId::new("claude").expect("p"),
        model: crate::ModelId::new("opus").expect("m"),
        reasoning_effort: None,
    };
    let other = ModelChoice {
        provider: ProviderId::new("cursor").expect("p"),
        model: crate::ModelId::new("composer").expect("m"),
        reasoning_effort: None,
    };
    let picked = suggest_reviewer(&author, &[same.clone(), other.clone()]).expect("choice");
    assert_eq!(picked.provider.as_str(), "cursor");
    let fallback = suggest_reviewer(&author, std::slice::from_ref(&same)).expect("same");
    assert_eq!(fallback.provider.as_str(), "claude");
    assert!(suggest_reviewer(&author, &[]).is_none());
}

#[test]
fn old_autonomy_payload_without_reviewer_loads_disabled() {
    let json = r#"{"mode":"manual","max_consecutive_failures":3,"budget":{}}"#;
    let policy: AutonomyPolicy = serde_json::from_str(json).expect("old payload");
    assert!(!policy.reviewer().enabled());
    let built = AutonomyPolicy::new(AutonomyMode::Manual, 3, Budget::default()).expect("policy");
    assert!(!built.reviewer().enabled());
}

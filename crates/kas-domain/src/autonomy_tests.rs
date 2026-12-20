use super::*;
use crate::{PermissionRequestId, PhaseId, TaskId};
use time::OffsetDateTime;
use uuid::Uuid;

#[test]
fn policy_rejects_failure_limit_outside_range() {
    let err = AutonomyPolicy::new(AutonomyMode::Auto, 0, Budget::default()).unwrap_err();
    assert!(matches!(
        err,
        crate::DomainError::Invalid {
            field: "max_consecutive_failures",
            ..
        }
    ));
    assert!(AutonomyPolicy::new(AutonomyMode::Manual, 11, Budget::default()).is_err());
}

#[test]
fn policy_accepts_one_through_ten_and_defaults_to_three() {
    let policy = AutonomyPolicy::new(AutonomyMode::Semi, 1, Budget::default()).unwrap();
    assert_eq!(policy.max_consecutive_failures(), 1);
    assert_eq!(AutonomyPolicy::new_default().max_consecutive_failures(), 3);
    assert_eq!(AutonomyPolicy::new_default().mode(), AutonomyMode::Manual);
}

#[test]
fn stop_then_resume_starts_a_new_run() {
    let start = OffsetDateTime::UNIX_EPOCH;
    let later = start + time::Duration::minutes(5);
    let running = AutonomyState::running(start);
    let stopped = running.stop(StopReason::UserPaused, later);
    assert!(stopped.is_stopped());
    let again = stopped.stop(StopReason::PlanFinished, later + time::Duration::minutes(1));
    assert_eq!(again, stopped);
    let resumed = stopped.resume(later);
    assert_eq!(resumed, AutonomyState::running(later));
}

#[test]
fn describe_texts_match_feed_wording() {
    let task = TaskId::from_uuid(Uuid::from_u128(7));
    assert_eq!(
        StopReason::BudgetTokens {
            used: 1_200_000,
            limit: 1_000_000,
        }
        .describe(),
        "budget: 1.2M of 1M tokens"
    );
    assert_eq!(
        StopReason::RepeatedFailures { task, count: 3 }.describe(),
        format!("task {task} failed 3 times")
    );
    assert_eq!(
        StopReason::BudgetTime { minutes: 30 }.describe(),
        "budget: 30 minutes"
    );
    assert_eq!(StopReason::PlanFinished.describe(), "plan finished");
    assert_eq!(StopReason::UserPaused.describe(), "user paused");
    let phase = PhaseId::from_uuid(Uuid::from_u128(2));
    assert_eq!(
        StopReason::PhaseFinished { phase }.describe(),
        format!("phase {phase} finished")
    );
    let request = PermissionRequestId::from_uuid(Uuid::from_u128(9));
    assert_eq!(
        StopReason::UnanswerablePermission { request }.describe(),
        format!("unanswerable permission {request}")
    );
}

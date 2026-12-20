//! Behaviour suite for [`AutonomyRepo`].

use crate::ports::{AutonomyRepo, ProjectRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{
    AutonomyMode, AutonomyPolicy, AutonomyState, AutonomyStopReason, Budget, ProjectId,
};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic autonomy-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn AutonomyRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(41));
    let other = ProjectId::from_uuid(Uuid::from_u128(42));
    save_suite_project(projects, project, "AutoAlpha", "autonomy-suite-a").await;
    save_suite_project(projects, other, "AutoBeta", "autonomy-suite-b").await;

    assert_eq!(unwrap_ok(repo.get(project).await).flatten(), None);

    let Some(policy) = unwrap_ok(AutonomyPolicy::new(
        AutonomyMode::Semi,
        4,
        Budget {
            max_tokens: Some(1_000),
            max_minutes: Some(30),
        },
    )) else {
        return;
    };
    let running = AutonomyState::running(OffsetDateTime::UNIX_EPOCH);
    unwrap_ok(repo.save(project, &policy, &running).await);
    let loaded = unwrap_ok(repo.get(project).await).flatten();
    assert_eq!(loaded, Some((policy.clone(), running.clone())));

    let stopped = running.stop(AutonomyStopReason::UserPaused, OffsetDateTime::UNIX_EPOCH);
    unwrap_ok(repo.save(project, &policy, &stopped).await);
    let loaded = unwrap_ok(repo.get(project).await).flatten();
    assert_eq!(loaded.map(|(_, state)| state), Some(stopped));
    assert_eq!(unwrap_ok(repo.get(other).await).flatten(), None);
}

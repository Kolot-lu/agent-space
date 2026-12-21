//! Behaviour suite for [`ReviewRepo`].

use crate::ports::{ProjectRepo, ReviewRepo, TaskRepo};
use crate::testing::suites::helpers::{save_suite_project, todo_task, unwrap_ok};
use kas_domain::{
    AgentId, ProjectId, ReviewId, ReviewState, ReviewVerdict, TaskId, TaskReviewRecord,
};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic review-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, tasks: &dyn TaskRepo, repo: &dyn ReviewRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(81));
    let other = ProjectId::from_uuid(Uuid::from_u128(82));
    save_suite_project(projects, project, "RevAlpha", "review-suite-a").await;
    save_suite_project(projects, other, "RevBeta", "review-suite-b").await;
    let task_a = TaskId::from_uuid(Uuid::from_u128(83));
    let task_b = TaskId::from_uuid(Uuid::from_u128(84));
    persist_task(tasks, task_a, project, "one").await;
    persist_task(tasks, task_b, project, "two").await;

    let missing = ReviewId::from_uuid(Uuid::from_u128(90));
    assert_eq!(unwrap_ok(repo.get(missing).await).flatten(), None);
    assert!(
        unwrap_ok(repo.next_pending(project).await)
            .flatten()
            .is_none()
    );
    assert!(unwrap_ok(repo.running(project).await).flatten().is_none());
    assert_eq!(
        unwrap_ok(repo.list_for_task(task_a).await).unwrap_or_default(),
        [] as [TaskReviewRecord; 0]
    );

    let t0 = OffsetDateTime::UNIX_EPOCH;
    let author = AgentId::from_uuid(Uuid::from_u128(85));
    let first = TaskReviewRecord::new(
        ReviewId::from_uuid(Uuid::from_u128(91)),
        project,
        task_a,
        author,
        t0,
    );
    let second = TaskReviewRecord::new(
        ReviewId::from_uuid(Uuid::from_u128(92)),
        project,
        task_b,
        author,
        t0 + Duration::seconds(1),
    );
    assert!(repo.save(&first).await.is_ok());
    assert!(repo.save(&second).await.is_ok());

    let pending = unwrap_ok(repo.next_pending(project).await).flatten();
    assert_eq!(pending.as_ref().map(TaskReviewRecord::id), Some(first.id()));
    let listed = unwrap_ok(repo.list_for_task(task_a).await).unwrap_or_default();
    assert_eq!(listed.len(), 1);

    let mut running = first.clone();
    assert!(
        running
            .start(AgentId::from_uuid(Uuid::from_u128(86)))
            .is_ok()
    );
    assert!(repo.save(&running).await.is_ok());
    assert!(matches!(
        unwrap_ok(repo.running(project).await)
            .flatten()
            .as_ref()
            .map(TaskReviewRecord::state),
        Some(ReviewState::Running { .. })
    ));
    let next = unwrap_ok(repo.next_pending(project).await).flatten();
    assert_eq!(next.as_ref().map(TaskReviewRecord::id), Some(second.id()));

    assert!(
        running
            .complete(
                ReviewVerdict::Approve,
                "ok",
                Vec::new(),
                t0 + Duration::seconds(2),
            )
            .is_ok()
    );
    assert!(repo.save(&running).await.is_ok());
    let latest = unwrap_ok(repo.latest_for_task(task_a).await).flatten();
    assert!(matches!(
        latest.as_ref().map(TaskReviewRecord::state),
        Some(ReviewState::Done { .. })
    ));
    assert!(unwrap_ok(repo.running(project).await).flatten().is_none());
}

async fn persist_task(tasks: &dyn TaskRepo, id: TaskId, project: ProjectId, title: &str) {
    let Some(task) = todo_task(id, project, title) else {
        return;
    };
    assert!(tasks.save(&task).await.is_ok());
}

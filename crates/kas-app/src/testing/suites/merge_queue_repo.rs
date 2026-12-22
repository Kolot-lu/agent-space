//! Behaviour suite for [`MergeQueueRepo`].

use crate::ports::{MergeQueueRepo, ProjectRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{
    MergeEntry, MergeEntryId, MergeFailure, MergeStep, NewMergeEntry, ProjectId, RepoId, TaskId,
};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic merge-queue checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn MergeQueueRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(101));
    let other = ProjectId::from_uuid(Uuid::from_u128(102));
    save_suite_project(projects, project, "MqAlpha", "merge-queue-a").await;
    save_suite_project(projects, other, "MqBeta", "merge-queue-b").await;
    missing_and_dup(repo, project).await;
    lists_and_order(repo, project, other).await;
    finished_prune(repo, project).await;
}

fn entry(
    n: u128,
    project: ProjectId,
    task: u128,
    repo: u128,
    at: OffsetDateTime,
) -> Option<MergeEntry> {
    MergeEntry::new(NewMergeEntry {
        id: MergeEntryId::from_uuid(Uuid::from_u128(n)),
        project,
        task: TaskId::from_uuid(Uuid::from_u128(task)),
        repo: RepoId::from_uuid(Uuid::from_u128(repo)),
        repo_name: format!("r{repo}"),
        branch: "kas/p/w".into(),
        target: "main".into(),
        now: at,
    })
    .ok()
}

async fn missing_and_dup(repo: &dyn MergeQueueRepo, project: ProjectId) {
    let missing = MergeEntryId::from_uuid(Uuid::from_u128(1));
    assert_eq!(unwrap_ok(repo.get(missing).await).flatten(), None);
    let Some(first) = entry(11, project, 21, 31, OffsetDateTime::UNIX_EPOCH) else {
        unreachable!("valid merge entry");
    };
    assert!(repo.insert(&first).await.is_ok());
    assert!(repo.insert(&first).await.is_err());
    let loaded = unwrap_ok(repo.get(first.id()).await).flatten();
    assert_eq!(loaded.as_ref().map(MergeEntry::id), Some(first.id()));
    let mut updated = first.clone();
    assert!(
        updated
            .advance_to(MergeStep::Updating, OffsetDateTime::UNIX_EPOCH)
            .is_ok()
    );
    assert!(repo.update(&updated).await.is_ok());
    let Some(missing_update) = entry(99, project, 21, 31, OffsetDateTime::UNIX_EPOCH) else {
        unreachable!("valid merge entry");
    };
    assert!(repo.update(&missing_update).await.is_err());
}

async fn lists_and_order(repo: &dyn MergeQueueRepo, project: ProjectId, other: ProjectId) {
    let later = OffsetDateTime::UNIX_EPOCH + Duration::seconds(2);
    let Some(second) = entry(12, project, 22, 31, later) else {
        unreachable!("valid merge entry");
    };
    let Some(foreign) = entry(13, other, 23, 32, OffsetDateTime::UNIX_EPOCH) else {
        unreachable!("valid merge entry");
    };
    assert!(repo.insert(&second).await.is_ok());
    assert!(repo.insert(&foreign).await.is_ok());
    let listed = unwrap_ok(repo.list_project(project).await).unwrap_or_default();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].id(), MergeEntryId::from_uuid(Uuid::from_u128(11)));
    assert_eq!(listed[1].id(), second.id());
    let active = unwrap_ok(repo.list_active().await).unwrap_or_default();
    assert!(active.iter().any(|item| item.id() == second.id()));
    assert!(active.iter().any(|item| item.project() == other));
}

async fn finished_prune(repo: &dyn MergeQueueRepo, project: ProjectId) {
    let Some(mut done) =
        unwrap_ok(repo.get(MergeEntryId::from_uuid(Uuid::from_u128(12))).await).flatten()
    else {
        unreachable!("second entry stored");
    };
    let t1 = OffsetDateTime::UNIX_EPOCH + Duration::seconds(3);
    assert!(done.advance_to(MergeStep::Updating, t1).is_ok());
    assert!(
        done.advance_to(MergeStep::Merged { commit: None }, t1)
            .is_ok()
    );
    assert!(repo.update(&done).await.is_ok());
    let Some(mut blocked) = entry(14, project, 24, 31, t1) else {
        unreachable!("valid merge entry");
    };
    assert!(
        blocked
            .advance_to(
                MergeStep::Blocked {
                    reason: MergeFailure::TargetMoving,
                },
                t1,
            )
            .is_ok()
    );
    assert!(repo.insert(&blocked).await.is_ok());
    let cutoff = t1 + Duration::seconds(1);
    let deleted = unwrap_ok(repo.delete_finished_before(cutoff).await).unwrap_or(0);
    assert!(deleted >= 1);
    assert!(unwrap_ok(repo.get(done.id()).await).flatten().is_none());
    assert!(unwrap_ok(repo.get(blocked.id()).await).flatten().is_some());
    let active = unwrap_ok(repo.list_active().await).unwrap_or_default();
    assert!(active.iter().any(|item| item.id() == blocked.id()));
    assert!(!active.iter().any(|item| item.id() == done.id()));
}

#[cfg(test)]
mod fake_suite {
    use super::run;
    use crate::testing::repos::{FakeMergeQueueRepo, InMemoryProjectRepo};

    #[tokio::test]
    async fn fake_merge_queue_repo_suite() {
        let projects = InMemoryProjectRepo::new();
        let repo = FakeMergeQueueRepo::new();
        run(&projects, &repo).await;
    }
}

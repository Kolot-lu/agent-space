//! Behaviour suite for [`ForgeLinkRepo`].

use crate::ports::{ForgeLinkRepo, ProjectRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{
    CiState, ForgeLink, ForgeLinkId, ForgeLinkKind, NewForgeLink, PrState, ProjectId, RepoId,
    TaskId,
};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic forge-link checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn ForgeLinkRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(201));
    let other = ProjectId::from_uuid(Uuid::from_u128(202));
    save_suite_project(projects, project, "FgAlpha", "forge-a").await;
    save_suite_project(projects, other, "FgBeta", "forge-b").await;
    missing_and_dup(repo, project).await;
    lists_and_find(repo, project, other).await;
}

fn link(
    n: u128,
    project: ProjectId,
    task: u128,
    repo: u128,
    number: u64,
    kind: ForgeLinkKind,
) -> Option<ForgeLink> {
    ForgeLink::new(NewForgeLink {
        kind,
        number,
        repo: RepoId::from_uuid(Uuid::from_u128(repo)),
        task: TaskId::from_uuid(Uuid::from_u128(task)),
        project,
        id: ForgeLinkId::from_uuid(Uuid::from_u128(n)),
        url: format!("https://forge.example/item/{number}"),
        state: PrState::Open,
        ci: CiState::None,
        blocked: None,
        synced_at: OffsetDateTime::UNIX_EPOCH,
        cursor: None,
    })
    .ok()
}

async fn missing_and_dup(repo: &dyn ForgeLinkRepo, project: ProjectId) {
    let missing = ForgeLinkId::from_uuid(Uuid::from_u128(1));
    assert_eq!(unwrap_ok(repo.get(missing).await).flatten(), None);
    let Some(first) = link(11, project, 21, 31, 7, ForgeLinkKind::Issue) else {
        unreachable!("valid forge link");
    };
    assert!(repo.insert(&first).await.is_ok());
    assert!(repo.insert(&first).await.is_err());
    let loaded = unwrap_ok(repo.get(first.id()).await).flatten();
    assert_eq!(loaded.as_ref().map(ForgeLink::id), Some(first.id()));
    let Some(missing_update) = link(99, project, 21, 31, 8, ForgeLinkKind::Issue) else {
        unreachable!("valid forge link");
    };
    assert!(repo.update(&missing_update).await.is_err());
    round_trip_update(repo, project).await;
}

async fn round_trip_update(repo: &dyn ForgeLinkRepo, project: ProjectId) {
    let id = ForgeLinkId::from_uuid(Uuid::from_u128(14));
    let Ok(changed) = ForgeLink::new(NewForgeLink {
        id,
        project,
        task: TaskId::from_uuid(Uuid::from_u128(24)),
        repo: RepoId::from_uuid(Uuid::from_u128(34)),
        kind: ForgeLinkKind::CiFailure {
            pr: 5,
            head_sha: "f00".into(),
        },
        number: 5,
        url: "https://forge.example/item/5".into(),
        state: PrState::Merged,
        ci: CiState::Failure {
            checks: vec!["unit".into()],
        },
        blocked: Some("merge refused".into()),
        synced_at: OffsetDateTime::UNIX_EPOCH,
        cursor: Some("c1".into()),
    }) else {
        unreachable!("valid forge link");
    };
    assert!(repo.insert(&changed).await.is_ok());
    let loaded = unwrap_ok(repo.get(id).await).flatten();
    assert_eq!(loaded.as_ref(), Some(&changed));
    assert!(repo.update(&changed).await.is_ok());
}

async fn lists_and_find(repo: &dyn ForgeLinkRepo, project: ProjectId, other: ProjectId) {
    let Some(pr) = link(
        12,
        project,
        22,
        31,
        3,
        ForgeLinkKind::PullRequest {
            branch: "kas/task".into(),
            head_sha: "abc123".into(),
        },
    ) else {
        unreachable!("valid forge link");
    };
    let Some(foreign) = link(13, other, 23, 32, 9, ForgeLinkKind::Issue) else {
        unreachable!("valid forge link");
    };
    assert!(repo.insert(&pr).await.is_ok());
    assert!(repo.insert(&foreign).await.is_ok());
    let listed = unwrap_ok(repo.list_project(project).await).unwrap_or_default();
    assert_eq!(listed.len(), 3);
    let by_task =
        unwrap_ok(repo.list_task(TaskId::from_uuid(Uuid::from_u128(21))).await).unwrap_or_default();
    assert_eq!(by_task.len(), 1);
    let found = unwrap_ok(
        repo.find_issue(project, RepoId::from_uuid(Uuid::from_u128(31)), 7)
            .await,
    )
    .flatten();
    assert_eq!(found.as_ref().map(ForgeLink::number), Some(7));
    let missing = unwrap_ok(
        repo.find_issue(project, RepoId::from_uuid(Uuid::from_u128(31)), 3)
            .await,
    )
    .flatten();
    assert!(missing.is_none());
}

#[cfg(test)]
mod fake_suite {
    use super::run;
    use crate::testing::repos::{FakeForgeLinkRepo, InMemoryProjectRepo};

    #[tokio::test]
    async fn fake_forge_link_repo_suite() {
        let projects = InMemoryProjectRepo::new();
        let repo = FakeForgeLinkRepo::new();
        run(&projects, &repo).await;
    }
}

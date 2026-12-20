//! Behaviour suite for [`ChangesetRepo`].

use crate::ports::{ChangesetRepo, ProjectRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{
    AutonomyPolicy, ChangeAuthor, ChangeKind, Changeset, ChangesetId, ItemStatus, ProjectId,
};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic changeset-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn ChangesetRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(51));
    let other = ProjectId::from_uuid(Uuid::from_u128(52));
    save_suite_project(projects, project, "ChgAlpha", "changeset-suite-a").await;
    save_suite_project(projects, other, "ChgBeta", "changeset-suite-b").await;

    let missing = ChangesetId::from_uuid(Uuid::from_u128(90));
    assert!(unwrap_ok(repo.get(missing).await).flatten().is_none());
    let empty = unwrap_ok(repo.list_by_project(project, false, 10).await);
    assert_eq!(empty.unwrap_or_default().len(), 0);

    let t0 = OffsetDateTime::UNIX_EPOCH;
    let rows = [
        must_changeset(1, project, t0, "first"),
        must_changeset(2, project, t0 + Duration::seconds(1), "second"),
        must_changeset(3, project, t0 + Duration::seconds(1), "third"),
        must_changeset(4, other, t0 + Duration::seconds(3), "other"),
    ];
    for row in rows.iter().flatten() {
        assert!(repo.save(row).await.is_ok());
    }
    let Some(first) = rows[0].as_ref() else {
        return;
    };
    let loaded = unwrap_ok(repo.get(first.id()).await).flatten();
    assert_eq!(loaded.as_ref().map(Changeset::reason), Some("first"));

    let listed = unwrap_ok(repo.list_by_project(project, false, 10).await).unwrap_or_default();
    assert_eq!(
        reasons(&listed),
        vec!["third".to_owned(), "second".to_owned(), "first".to_owned()]
    );
    let limited = unwrap_ok(repo.list_by_project(project, false, 2).await).unwrap_or_default();
    assert_eq!(
        reasons(&limited),
        vec!["third".to_owned(), "second".to_owned()]
    );
    let foreign = unwrap_ok(repo.list_by_project(other, false, 10).await).unwrap_or_default();
    assert_eq!(reasons(&foreign), vec!["other".to_owned()]);

    let later = t0 + Duration::seconds(4);
    let mut closed = first.clone();
    assert!(closed.mark(0, ItemStatus::Rejected, None, later).is_ok());
    assert!(repo.save(&closed).await.is_ok());
    let replaced = unwrap_ok(repo.get(first.id()).await).flatten();
    assert!(matches!(
        replaced.as_ref().map(|row| row.items()[0].status()),
        Some(ItemStatus::Rejected)
    ));
    assert_eq!(replaced.as_ref().map(Changeset::open), Some(false));

    let open_only = unwrap_ok(repo.list_by_project(project, true, 10).await).unwrap_or_default();
    assert_eq!(
        reasons(&open_only),
        vec!["third".to_owned(), "second".to_owned()]
    );
}

fn reasons(rows: &[Changeset]) -> Vec<String> {
    rows.iter().map(|row| row.reason().to_owned()).collect()
}

fn must_changeset(
    n: u128,
    project: ProjectId,
    at: OffsetDateTime,
    reason: &str,
) -> Option<Changeset> {
    unwrap_ok(Changeset::new(
        ChangesetId::from_uuid(Uuid::from_u128(60 + n)),
        project,
        ChangeAuthor::User,
        reason.into(),
        vec![ChangeKind::StartIndexing],
        &AutonomyPolicy::new_default(),
        at,
    ))
}

#[cfg(test)]
mod fake_suite {
    use super::run;
    use crate::testing::repos::{FakeChangesetRepo, InMemoryProjectRepo};

    #[tokio::test]
    async fn fake_changeset_repo_suite() {
        run(&InMemoryProjectRepo::new(), &FakeChangesetRepo::new()).await;
    }
}

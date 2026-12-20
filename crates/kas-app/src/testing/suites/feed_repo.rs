//! Behaviour suite for [`FeedRepo`].

use crate::ports::{FeedRepo, ProjectRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{FeedEntry, FeedEntryId, FeedKind, ProjectId};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic feed-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn FeedRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(23));
    let other = ProjectId::from_uuid(Uuid::from_u128(24));
    save_suite_project(projects, project, "FeedAlpha", "feed-suite-a").await;
    save_suite_project(projects, other, "FeedBeta", "feed-suite-b").await;
    assert_eq!(
        unwrap_ok(repo.list(project, None, 10).await)
            .unwrap_or_default()
            .len(),
        0
    );

    let t0 = OffsetDateTime::UNIX_EPOCH;
    let (Some(one), Some(two), Some(three), Some(other_row)) = (
        must_entry(1, project, t0, "one"),
        must_entry(2, project, t0 + Duration::seconds(1), "two"),
        must_entry(3, project, t0 + Duration::seconds(2), "three"),
        must_entry(4, other, t0 + Duration::seconds(3), "other"),
    ) else {
        return;
    };
    let rows = [one, two, three, other_row];
    for row in &rows {
        assert!(repo.append(row).await.is_ok());
    }

    let newest = unwrap_ok(repo.list(project, None, 2).await).unwrap_or_default();
    assert_eq!(
        newest.iter().map(FeedEntry::id).collect::<Vec<_>>(),
        vec![rows[2].id(), rows[1].id()]
    );
    let older = unwrap_ok(repo.list(project, Some(rows[2].id()), 10).await).unwrap_or_default();
    assert_eq!(
        older.iter().map(FeedEntry::id).collect::<Vec<_>>(),
        vec![rows[1].id(), rows[0].id()]
    );
}

fn must_entry(n: u128, project: ProjectId, at: OffsetDateTime, text: &str) -> Option<FeedEntry> {
    unwrap_ok(FeedEntry::new(
        FeedEntryId::from_uuid(Uuid::from_u128(60 + n)),
        project,
        at,
        FeedKind::Status,
        None,
        text,
    ))
}

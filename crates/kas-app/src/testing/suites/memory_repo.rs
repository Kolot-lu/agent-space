//! Behaviour suite for [`MemoryRepo`].

use crate::ports::{MemoryRepo, ProjectRepo, RecordFilter};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::test_support::abs_path;
use kas_domain::{
    MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, Project, ProjectId, ProjectName,
    RecordLink, RecordStatus, Sender,
};
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic memory-repo checks against `repo`.
///
/// Creates parent projects in `projects` first so foreign keys succeed on SQLite.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn MemoryRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(21));
    let other = ProjectId::from_uuid(Uuid::from_u128(22));
    save_project(projects, project, "MemAlpha").await;
    save_project(projects, other, "MemBeta").await;

    let missing = MemoryRecordId::from_uuid(Uuid::from_u128(90));
    assert!(matches!(repo.get(missing).await, Ok(None)));

    let first = record(
        1,
        project,
        MemoryKind::Fact,
        "first",
        &["core"],
        "crates/a",
        OffsetDateTime::UNIX_EPOCH,
    );
    let second = record(
        2,
        project,
        MemoryKind::Decision,
        "second",
        &["ui"],
        "app/src",
        OffsetDateTime::UNIX_EPOCH + Duration::from_secs(1),
    );
    let third = record(
        3,
        project,
        MemoryKind::Fact,
        "third",
        &["core"],
        "crates/b",
        OffsetDateTime::UNIX_EPOCH + Duration::from_secs(2),
    );
    let foreign = record(
        4,
        other,
        MemoryKind::Fact,
        "other",
        &["core"],
        "crates/a",
        OffsetDateTime::UNIX_EPOCH + Duration::from_secs(3),
    );
    let (Some(first), Some(second), Some(third), Some(foreign)) = (first, second, third, foreign)
    else {
        return;
    };

    for item in [&first, &second, &third, &foreign] {
        assert!(repo.save(item).await.is_ok());
    }
    assert_eq!(
        repo.get(first.id()).await.ok().flatten().as_ref(),
        Some(&first)
    );
    let Some(updated) = upsert_first(repo, project, &first).await else {
        return;
    };
    assert_list(repo, project, &third, &second, &updated).await;
}

async fn upsert_first(
    repo: &dyn MemoryRepo,
    project: ProjectId,
    first: &MemoryRecord,
) -> Option<MemoryRecord> {
    let replacement = record(
        1,
        project,
        MemoryKind::Fact,
        "first-updated",
        &["core"],
        "crates/a",
        first.created_at(),
    )?;
    assert!(repo.save(&replacement).await.is_ok());
    assert_eq!(
        repo.get(first.id())
            .await
            .ok()
            .flatten()
            .as_ref()
            .map(MemoryRecord::title),
        Some("first-updated")
    );
    Some(replacement)
}

async fn assert_list(
    repo: &dyn MemoryRepo,
    project: ProjectId,
    third: &MemoryRecord,
    second: &MemoryRecord,
    updated: &MemoryRecord,
) {
    let listed = repo
        .list(project, &filter(Vec::new(), Vec::new(), None, None, 10))
        .await
        .ok();
    assert_eq!(
        listed
            .as_ref()
            .map(|rows| rows.iter().map(MemoryRecord::id).collect::<Vec<_>>()),
        Some(vec![third.id(), second.id(), updated.id()])
    );
    let limited = repo
        .list(project, &filter(Vec::new(), Vec::new(), None, None, 2))
        .await
        .ok();
    assert_eq!(limited.as_ref().map(Vec::len), Some(2));
    let facts = repo
        .list(
            project,
            &filter(vec![MemoryKind::Fact], Vec::new(), None, None, 10),
        )
        .await
        .ok();
    assert_eq!(facts.as_ref().map(Vec::len), Some(2));
    let tagged = repo
        .list(
            project,
            &filter(Vec::new(), Vec::new(), Some("ui".into()), None, 10),
        )
        .await
        .ok();
    assert_eq!(
        tagged
            .as_ref()
            .map(|rows| rows.iter().map(MemoryRecord::id).collect::<Vec<_>>()),
        Some(vec![second.id()])
    );
    let prefixed = repo
        .list(
            project,
            &filter(Vec::new(), Vec::new(), None, Some("crates/".into()), 10),
        )
        .await
        .ok();
    assert_eq!(prefixed.as_ref().map(Vec::len), Some(2));
    let active = repo
        .list(
            project,
            &filter(Vec::new(), vec![RecordStatus::Active], None, None, 10),
        )
        .await
        .ok();
    assert_eq!(active.as_ref().map(Vec::len), Some(3));
}

fn filter(
    kinds: Vec<MemoryKind>,
    statuses: Vec<RecordStatus>,
    tag: Option<String>,
    path_prefix: Option<String>,
    limit: usize,
) -> RecordFilter {
    RecordFilter {
        kinds,
        statuses,
        tag,
        path_prefix,
        limit,
    }
}

fn record(
    id: u128,
    project: ProjectId,
    kind: MemoryKind,
    title: &str,
    tags: &[&str],
    path: &str,
    at: OffsetDateTime,
) -> Option<MemoryRecord> {
    unwrap_ok(MemoryRecord::new(
        MemoryRecordId::from_uuid(Uuid::from_u128(id)),
        project,
        Sender::User,
        NewRecord {
            kind,
            title: title.into(),
            body: format!("body of {title}"),
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
            links: vec![RecordLink::Path(path.into())],
        },
        at,
    ))
}

async fn save_project(projects: &dyn ProjectRepo, id: ProjectId, name: &str) {
    let Some(name) = unwrap_ok(ProjectName::new(name)) else {
        return;
    };
    let mut project = Project::new(id, name, OffsetDateTime::UNIX_EPOCH);
    assert!(project.set_root(abs_path("memory-suite")).is_ok());
    assert!(projects.save(&project).await.is_ok());
}

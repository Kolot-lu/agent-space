//! Behaviour suite for [`AttachmentRepo`].

use crate::ports::AttachmentRepo;
use crate::ports::Clock;
use crate::ports::ProjectRepo;
use crate::testing::FixedClock;
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::Attachment;
use kas_domain::AttachmentId;
use kas_domain::Project;
use kas_domain::ProjectId;
use kas_domain::ProjectName;
use kas_domain::test_support::abs_path;
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

const HASH_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const HASH_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// Runs the generic attachment-repo checks against `repo`.
///
/// Creates parent projects in `projects` first so foreign keys succeed on SQLite.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn AttachmentRepo) {
    let clock = FixedClock::new(OffsetDateTime::UNIX_EPOCH);
    let project = ProjectId::from_uuid(Uuid::from_u128(11));
    let other = ProjectId::from_uuid(Uuid::from_u128(12));
    save_project(projects, project, "Alpha", clock.now()).await;
    save_project(projects, other, "Beta", clock.now()).await;

    let missing = AttachmentId::from_uuid(Uuid::from_u128(90));
    assert!(matches!(unwrap_ok(repo.get(missing).await), Some(None)));
    assert!(matches!(
        unwrap_ok(repo.list_by_project(project, 10).await),
        Some(list) if list.is_empty()
    ));
    assert!(matches!(
        unwrap_ok(repo.find_by_hash(project, HASH_A).await),
        Some(None)
    ));

    let Some(first) = sample(Uuid::from_u128(1), project, "one.txt", HASH_A, clock.now()) else {
        return;
    };
    clock.advance(Duration::from_secs(1));
    let Some(second) = sample(Uuid::from_u128(2), project, "two.txt", HASH_B, clock.now()) else {
        return;
    };
    clock.advance(Duration::from_secs(1));
    let Some(third) = sample(
        Uuid::from_u128(3),
        project,
        "three.txt",
        HASH_A,
        clock.now(),
    ) else {
        return;
    };
    let Some(foreign) = sample(Uuid::from_u128(4), other, "other.txt", HASH_A, clock.now()) else {
        return;
    };

    assert!(repo.save(&first).await.is_ok());
    assert!(repo.save(&second).await.is_ok());
    assert!(repo.save(&third).await.is_ok());
    assert!(repo.save(&foreign).await.is_ok());

    assert_eq!(
        unwrap_ok(repo.get(first.id()).await).flatten().as_ref(),
        Some(&first)
    );

    let listed = unwrap_ok(repo.list_by_project(project, 2).await);
    assert_eq!(
        listed
            .as_ref()
            .map(|rows| rows.iter().map(Attachment::id).collect::<Vec<_>>()),
        Some(vec![third.id(), second.id()])
    );

    let found = unwrap_ok(repo.find_by_hash(project, HASH_A).await).flatten();
    assert_eq!(found.as_ref().map(Attachment::id), Some(first.id()));
    assert!(matches!(
        unwrap_ok(repo.find_by_hash(other, HASH_B).await),
        Some(None)
    ));
}

async fn save_project(projects: &dyn ProjectRepo, id: ProjectId, name: &str, at: OffsetDateTime) {
    let Some(name) = unwrap_ok(ProjectName::new(name)) else {
        return;
    };
    let mut project = Project::new(id, name, at);
    assert!(project.set_root(abs_path("attach-suite")).is_ok());
    assert!(projects.save(&project).await.is_ok());
}

fn sample(
    id_bytes: Uuid,
    project: ProjectId,
    name: &str,
    sha256: &str,
    at: OffsetDateTime,
) -> Option<Attachment> {
    unwrap_ok(Attachment::new(
        AttachmentId::from_uuid(id_bytes),
        project,
        name.into(),
        "text/plain".into(),
        4,
        sha256.into(),
        at,
    ))
}

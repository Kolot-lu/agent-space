//! Behaviour suite for [`UploadRepo`].

use crate::ports::{ProjectRepo, UploadRecord, UploadRepo};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::test_support::abs_path;
use kas_domain::{Project, ProjectId, ProjectName, UploadId};
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

const HASH_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const HASH_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// Runs the generic upload-repo checks against `repo`.
///
/// Creates parent projects in `projects` first so foreign keys succeed on SQLite.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn UploadRepo) {
    let start = OffsetDateTime::UNIX_EPOCH;
    let project = ProjectId::from_uuid(Uuid::from_u128(21));
    let other = ProjectId::from_uuid(Uuid::from_u128(22));
    save_project(projects, project, "Alpha", start).await;
    save_project(projects, other, "Beta", start).await;

    let missing = UploadId::from_uuid(Uuid::from_u128(99));
    assert!(matches!(unwrap_ok(repo.get(missing).await), Some(None)));
    assert!(repo.delete(missing).await.is_ok());
    assert!(repo.set_received(missing, 1, start).await.is_ok());

    let later = start + Duration::from_secs(60);
    let first = sample(1, project, HASH_A, 10, start);
    let second = sample(2, project, HASH_A, 10, later);
    let other_size = sample(3, project, HASH_A, 11, start);
    let foreign = sample(4, other, HASH_B, 10, start);
    for row in [&second, &first, &other_size, &foreign] {
        assert!(repo.save(row).await.is_ok());
    }

    assert_eq!(
        unwrap_ok(repo.get(first.id).await),
        Some(Some(first.clone()))
    );
    let open = unwrap_ok(repo.find_open(project, HASH_A, 10).await).flatten();
    assert_eq!(open.map(|row| row.id), Some(first.id), "oldest wins");
    assert!(matches!(
        unwrap_ok(repo.find_open(project, HASH_B, 10).await),
        Some(None)
    ));
    assert!(matches!(
        unwrap_ok(repo.find_open(other, HASH_A, 10).await),
        Some(None)
    ));

    assert!(repo.set_received(first.id, 7, later).await.is_ok());
    let updated = unwrap_ok(repo.get(first.id).await).flatten();
    assert_eq!(
        updated.map(|row| (row.received, row.updated_at)),
        Some((7, later))
    );

    let cutoff = start + Duration::from_secs(30);
    let stale = unwrap_ok(repo.stale(cutoff).await).unwrap_or_default();
    let ids: Vec<UploadId> = stale.iter().map(|row| row.id).collect();
    assert_eq!(ids, vec![other_size.id, foreign.id]);
    assert!(unwrap_ok(repo.stale(start).await).is_some_and(|rows| rows.is_empty()));

    assert!(repo.delete(first.id).await.is_ok());
    assert!(matches!(unwrap_ok(repo.get(first.id).await), Some(None)));
}

async fn save_project(projects: &dyn ProjectRepo, id: ProjectId, name: &str, at: OffsetDateTime) {
    let Some(name) = unwrap_ok(ProjectName::new(name)) else {
        return;
    };
    let mut project = Project::new(id, name, at);
    assert!(project.set_root(abs_path("upload-suite")).is_ok());
    assert!(projects.save(&project).await.is_ok());
}

fn sample(n: u128, project: ProjectId, sha: &str, size: u64, at: OffsetDateTime) -> UploadRecord {
    UploadRecord {
        id: UploadId::from_uuid(Uuid::from_u128(n)),
        project,
        name: "big.bin".into(),
        mime: "application/octet-stream".into(),
        size,
        sha256: sha.into(),
        received: 0,
        updated_at: at,
    }
}

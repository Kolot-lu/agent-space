//! Copy unpacked attachments into a repo folder.

use super::support::ready_files;
use kas_app::{AppError, ProjectScope};
use kas_domain::RepoId;
use uuid::Uuid;

#[tokio::test]
async fn copy_requires_unpack_and_hides_foreign_repo() {
    let (hx, git, project, service) = ready_files().await;
    let stored = service
        .add_bytes(
            project.id(),
            "pack.zip".into(),
            Some("application/zip".into()),
            b"PK".to_vec(),
        )
        .await
        .unwrap();
    let repo = project.repos().first().expect("repo").id();
    let err = service
        .copy_unpacked(
            ProjectScope::Project(project.id()),
            stored.id(),
            repo,
            "design".into(),
            false,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        AppError::Validation(ref message) if message == "Unpack the attachment first"
    ));
    service
        .unpack(ProjectScope::Project(project.id()), stored.id())
        .await
        .unwrap();
    let missing = RepoId::from_uuid(Uuid::from_u128(0x77));
    let foreign = service
        .copy_unpacked(
            ProjectScope::Project(project.id()),
            stored.id(),
            missing,
            "design".into(),
            false,
        )
        .await
        .unwrap_err();
    assert!(matches!(foreign, AppError::NotFound { entity: "repo", .. }));
    let _ = (hx, git);
}

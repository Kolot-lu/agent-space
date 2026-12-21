//! Attachment unpack use case: project scope and idempotent second call.

use super::same_missing::other_project;
use super::support::ready_files;
use kas_app::testing::FakeAttachmentFiles;
use kas_app::{AppError, AttachmentFiles, AttachmentService, ProjectScope};
use kas_domain::AttachmentId;
use std::sync::Arc;
use uuid::Uuid;

#[tokio::test]
async fn unpack_hides_foreign_attachment_as_missing() {
    let (hx, _git, project, service) = ready_files().await;
    let stored = store_zip(&service, project.id(), "pack.zip", b"PK").await;
    let (_other_git, other) = other_project(&hx.deps, "OtherUnpack").await;
    let foreign = store_zip(&service, other.id(), "other.zip", b"PK2").await;
    let err = service
        .unpack(ProjectScope::Project(project.id()), foreign.id())
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound { .. }));
    let missing = AttachmentId::from_uuid(Uuid::from_u128(0x99));
    let missing_err = service
        .unpack(ProjectScope::Project(project.id()), missing)
        .await
        .unwrap_err();
    assert!(matches!(missing_err, AppError::NotFound { .. }));
    service
        .unpack(ProjectScope::Project(project.id()), stored.id())
        .await
        .unwrap();
}

#[tokio::test]
async fn second_unpack_skips_the_port() {
    let (hx, _git, project, _service) = ready_files().await;
    let files = Arc::new(FakeAttachmentFiles::new());
    let mut deps = hx.deps.clone();
    deps.attachment_files = Arc::clone(&files) as Arc<dyn AttachmentFiles>;
    let service = AttachmentService::new(deps);
    let stored = store_zip(&service, project.id(), "pack.zip", b"zip-bytes").await;
    let first = service
        .unpack(ProjectScope::Project(project.id()), stored.id())
        .await
        .unwrap();
    assert!(first.summary.is_some());
    assert_eq!(files.unpack_calls().len(), 1);
    let second = service
        .unpack(ProjectScope::Project(project.id()), stored.id())
        .await
        .unwrap();
    assert!(second.summary.is_none());
    assert_eq!(second.dir, first.dir);
    assert_eq!(files.unpack_calls().len(), 1);
}

async fn store_zip(
    service: &AttachmentService,
    project: kas_domain::ProjectId,
    name: &str,
    bytes: &[u8],
) -> kas_domain::Attachment {
    service
        .add_bytes(
            project,
            name.into(),
            Some("application/zip".into()),
            bytes.to_vec(),
        )
        .await
        .unwrap()
}

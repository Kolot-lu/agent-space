//! Finish, cancel, dedupe-on-commit and sweep.

use super::support::{HELLO, HELLO_SHA, fixture, is_validation};
use kas_app::{AppError, UploadRepo};
use kas_domain::UploadId;
use std::time::Duration;
use uuid::Uuid;

#[tokio::test]
async fn finish_needs_every_byte_and_a_matching_hash() {
    let fx = fixture().await;
    let project = fx.project.id();
    let begun = fx
        .service
        .begin_upload(project, "hello.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    fx.service
        .upload_chunk(begun.upload, 0, HELLO[..5].to_vec())
        .await
        .unwrap();
    let early = fx.service.finish_upload(begun.upload).await.unwrap_err();
    assert!(is_validation(&early, "incomplete"));

    fx.service
        .upload_chunk(begun.upload, 5, b"Xworld".to_vec())
        .await
        .unwrap();
    let corrupt = fx.service.finish_upload(begun.upload).await.unwrap_err();
    assert!(is_validation(&corrupt, "Upload is corrupt (hash mismatch)"));
    assert!(fx.uploads.get(begun.upload).await.unwrap().is_none());
    assert_eq!(fx.files.count_under(std::path::Path::new("/fake")), 0);
    assert_eq!(fx.attachments().list(project, 10).await.unwrap().len(), 0);
}

#[tokio::test]
async fn finish_reuses_a_file_that_appeared_meanwhile() {
    let fx = fixture().await;
    let project = fx.project.id();
    let begun = fx
        .service
        .begin_upload(project, "hello.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    fx.service
        .upload_chunk(begun.upload, 0, HELLO.to_vec())
        .await
        .unwrap();
    let dest = fx
        .deps
        .attachment_files
        .path(project, HELLO_SHA, "hello.txt");
    fx.files.put_file(dest.clone(), HELLO);
    let done = fx.service.finish_upload(begun.upload).await.unwrap();
    assert_eq!(done.sha256(), HELLO_SHA);
    assert_eq!(fx.files.count_under(std::path::Path::new("/fake")), 0);
    assert_eq!(fx.files.file(&dest).as_deref(), Some(HELLO));
}

#[tokio::test]
async fn cancel_removes_part_and_row_and_unknown_ids_are_not_found() {
    let fx = fixture().await;
    let begun = fx
        .service
        .begin_upload(
            fx.project.id(),
            "hello.txt".into(),
            None,
            11,
            HELLO_SHA.into(),
        )
        .await
        .unwrap();
    fx.service
        .upload_chunk(begun.upload, 0, HELLO[..5].to_vec())
        .await
        .unwrap();
    fx.service.cancel_upload(begun.upload).await.unwrap();
    assert!(fx.uploads.get(begun.upload).await.unwrap().is_none());
    assert_eq!(fx.files.count_under(std::path::Path::new("/fake")), 0);

    let ghost = UploadId::from_uuid(Uuid::from_u128(7));
    for err in [
        fx.service.cancel_upload(ghost).await.unwrap_err(),
        fx.service
            .upload_chunk(ghost, 0, vec![1])
            .await
            .unwrap_err(),
        fx.service
            .finish_upload(ghost)
            .await
            .map(|_| ())
            .unwrap_err(),
    ] {
        assert!(matches!(
            err,
            AppError::NotFound {
                entity: "upload",
                ..
            }
        ));
    }
}

#[tokio::test]
async fn sweep_removes_uploads_untouched_for_a_day() {
    let fx = fixture().await;
    let project = fx.project.id();
    let old = fx
        .service
        .begin_upload(project, "old.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    fx.service
        .upload_chunk(old.upload, 0, HELLO[..5].to_vec())
        .await
        .unwrap();
    fx.clock.advance(Duration::from_hours(23));
    let fresh = fx
        .service
        .begin_upload(project, "new.txt".into(), None, 3, "d".repeat(64))
        .await
        .unwrap();
    assert_eq!(fx.service.sweep_stale().await.unwrap(), 0);
    fx.clock.advance(Duration::from_hours(2));
    assert_eq!(fx.service.sweep_stale().await.unwrap(), 1);
    assert!(fx.uploads.get(old.upload).await.unwrap().is_none());
    assert!(fx.uploads.get(fresh.upload).await.unwrap().is_some());
    assert_eq!(fx.files.count_under(std::path::Path::new("/fake")), 0);
}

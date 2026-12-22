//! Upload: begin, resume, dedupe, chunk checks, finish, cancel, sweep.

use super::support::{HELLO, HELLO_SHA, fixture, is_validation};
use kas_app::{AppError, CHUNK_BYTES, TransferFiles, UPLOAD_MAX_BYTES, UploadRepo};
use uuid::Uuid;

#[tokio::test]
async fn upload_in_two_chunks_lands_in_the_attachment_store() {
    let fx = fixture().await;
    let project = fx.project.id();
    let begun = fx
        .service
        .begin_upload(project, "hello.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    assert_eq!((begun.received, begun.chunk_bytes), (0, CHUNK_BYTES));
    assert!(begun.attachment.is_none());

    let first = fx
        .service
        .upload_chunk(begun.upload, 0, HELLO[..5].to_vec())
        .await
        .unwrap();
    assert_eq!(first.received, 5);
    fx.service
        .upload_chunk(begun.upload, 5, HELLO[5..].to_vec())
        .await
        .unwrap();

    let attachment = fx.service.finish_upload(begun.upload).await.unwrap();
    assert_eq!(attachment.name(), "hello.txt");
    assert_eq!(attachment.mime(), "text/plain");
    assert_eq!(attachment.sha256(), HELLO_SHA);
    assert_eq!(attachment.size(), 11);
    let stored = fx.attachments().file_path(&attachment);
    assert_eq!(fx.files.file(&stored).as_deref(), Some(HELLO));
    assert!(fx.uploads.get(begun.upload).await.unwrap().is_none());
    let part = fx.files.part_path(project, &begun.upload.to_string());
    assert!(fx.files.file(&part).is_none(), "the part was renamed away");
}

#[tokio::test]
async fn begin_resumes_from_the_persisted_byte_count() {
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

    let again = fx
        .service
        .begin_upload(project, "hello.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    assert_eq!((again.upload, again.received), (begun.upload, 5));
    fx.service
        .upload_chunk(again.upload, 5, HELLO[5..].to_vec())
        .await
        .unwrap();
    let done = fx.service.finish_upload(again.upload).await.unwrap();
    assert_eq!(done.sha256(), HELLO_SHA);
}

#[tokio::test]
async fn resume_trusts_the_part_file_when_it_is_shorter_than_recorded() {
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
    fx.files
        .delete_part(project, &begun.upload.to_string())
        .await
        .unwrap();
    let again = fx
        .service
        .begin_upload(project, "hello.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    assert_eq!(again.received, 0);
}

#[tokio::test]
async fn known_content_is_a_duplicate_with_nothing_to_send() {
    let fx = fixture().await;
    let project = fx.project.id();
    let existing = fx
        .attachments()
        .add_bytes(project, "first.txt".into(), None, HELLO.to_vec())
        .await
        .unwrap();
    let begun = fx
        .service
        .begin_upload(project, "second.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    assert_eq!(begun.received, 11);
    assert_eq!(begun.attachment.map(|a| a.id()), Some(existing.id()));
}

#[tokio::test]
async fn begin_validates_name_size_hash_and_project() {
    let fx = fixture().await;
    let project = fx.project.id();
    let begin = |name: &str, size: u64, sha: &str| {
        fx.service
            .begin_upload(project, name.into(), None, size, sha.into())
    };
    assert!(is_validation(
        &begin("a.txt", 0, HELLO_SHA).await.unwrap_err(),
        "File is empty."
    ));
    let big = begin("a.bin", UPLOAD_MAX_BYTES + 1, HELLO_SHA)
        .await
        .unwrap_err();
    assert!(is_validation(&big, "The limit is 2 GB."));
    assert!(matches!(
        begin("a/b.txt", 5, HELLO_SHA).await.unwrap_err(),
        AppError::Domain(_)
    ));
    assert!(matches!(
        begin("a.txt", 5, "nothex").await.unwrap_err(),
        AppError::Domain(_)
    ));
    let unknown = kas_domain::ProjectId::from_uuid(Uuid::from_u128(404));
    let err = fx
        .service
        .begin_upload(unknown, "a.txt".into(), None, 5, HELLO_SHA.into())
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}

#[tokio::test]
async fn wrong_offset_is_a_conflict_that_names_the_expected_offset() {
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
    for offset in [0, 4, 6] {
        let err = fx
            .service
            .upload_chunk(begun.upload, offset, b"xx".to_vec())
            .await
            .unwrap_err();
        assert!(matches!(&err, AppError::Conflict(m) if m == "expected offset 5"));
    }
}

#[tokio::test]
async fn bad_chunks_write_nothing() {
    let fx = fixture().await;
    let size = u64::from(CHUNK_BYTES) + 10;
    let big_sha = "c".repeat(64);
    let begun = fx
        .service
        .begin_upload(fx.project.id(), "big.bin".into(), None, size, big_sha)
        .await
        .unwrap();
    let too_long = vec![1_u8; usize::try_from(CHUNK_BYTES).unwrap() + 1];
    let err = fx
        .service
        .upload_chunk(begun.upload, 0, too_long)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));
    let err = fx
        .service
        .upload_chunk(begun.upload, 0, Vec::new())
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));

    let small = fx
        .service
        .begin_upload(fx.project.id(), "s.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    let err = fx
        .service
        .upload_chunk(small.upload, 0, vec![0_u8; 12])
        .await
        .unwrap_err();
    assert!(is_validation(&err, "past the declared file size"));
    let again = fx
        .service
        .begin_upload(fx.project.id(), "s.txt".into(), None, 11, HELLO_SHA.into())
        .await
        .unwrap();
    assert_eq!(again.received, 0);
    assert_eq!(fx.files.count_under(std::path::Path::new("/fake")), 0);
}

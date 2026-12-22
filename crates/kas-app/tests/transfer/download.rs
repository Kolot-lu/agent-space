//! Download: attachments, project files, folders, escapes and cleanup.

use super::support::{HELLO, HELLO_SHA, fixture, is_validation};
use kas_app::{AppError, DownloadSource};
use kas_domain::DownloadId;
use uuid::Uuid;

async fn read_all(fx: &super::support::Fx, id: DownloadId, size: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let offset = u64::try_from(out.len()).unwrap();
        let chunk = fx.service.download_chunk(id, offset).await.unwrap();
        out.extend_from_slice(&chunk.data);
        if chunk.eof {
            break;
        }
    }
    assert_eq!(u64::try_from(out.len()).unwrap(), size);
    out
}

#[tokio::test]
async fn attachment_downloads_with_matching_size_and_hash() {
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
    let att = fx.service.finish_upload(begun.upload).await.unwrap();

    let info = fx
        .service
        .begin_download(DownloadSource::Attachment(att.id()))
        .await
        .unwrap();
    assert_eq!(
        (info.name.as_str(), info.size, info.sha256.as_str()),
        ("hello.txt", 11, HELLO_SHA)
    );
    assert_eq!(read_all(&fx, info.download, info.size).await, HELLO);
    fx.service.finish_download(info.download).await.unwrap();
    let after = fx
        .service
        .download_chunk(info.download, 0)
        .await
        .unwrap_err();
    assert!(matches!(
        after,
        AppError::NotFound {
            entity: "download",
            ..
        }
    ));
    fx.service.finish_download(info.download).await.unwrap();
}

#[tokio::test]
async fn project_file_downloads_by_relative_path() {
    let fx = fixture().await;
    let root = fx.project.root().to_path_buf();
    fx.files.put_file(root.join("docs/note.txt"), b"abc");
    let info = fx
        .service
        .begin_download(DownloadSource::ProjectPath {
            project: fx.project.id(),
            path: "docs/note.txt".into(),
        })
        .await
        .unwrap();
    assert_eq!((info.name.as_str(), info.size), ("note.txt", 3));
    assert_eq!(
        info.sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(read_all(&fx, info.download, 3).await, b"abc");
}

#[tokio::test]
async fn folder_comes_back_as_a_zip_that_is_removed_at_finish() {
    let fx = fixture().await;
    let root = fx.project.root().to_path_buf();
    fx.files.put_dir(root.join("docs"));
    fx.files.put_file(root.join("docs/a.txt"), b"abc");
    fx.files.put_file(root.join("docs/b.txt"), b"de");
    fx.files.put_file(root.join("other.txt"), b"zzz");
    fx.files.set_skipped_links(2);
    let before = fx.files.count_under(std::path::Path::new("/fake"));
    let info = fx
        .service
        .begin_download(DownloadSource::ProjectPath {
            project: fx.project.id(),
            path: "docs".into(),
        })
        .await
        .unwrap();
    assert_eq!((info.name.as_str(), info.size), ("docs.zip", 5));
    assert_eq!(
        fx.files.count_under(std::path::Path::new("/fake")),
        before + 1
    );
    assert_eq!(read_all(&fx, info.download, 5).await, b"abcde");
    fx.service.finish_download(info.download).await.unwrap();
    assert_eq!(fx.files.count_under(std::path::Path::new("/fake")), before);
}

#[tokio::test]
async fn escapes_and_missing_paths_are_refused() {
    let fx = fixture().await;
    let project = fx.project.id();
    for path in ["../secret.txt", "docs/../../secret.txt", "/etc/passwd"] {
        let err = fx
            .service
            .begin_download(DownloadSource::ProjectPath {
                project,
                path: path.into(),
            })
            .await
            .unwrap_err();
        assert!(is_validation(&err, "outside the project"), "{path}");
    }
    let missing = fx
        .service
        .begin_download(DownloadSource::ProjectPath {
            project,
            path: "nope.txt".into(),
        })
        .await
        .unwrap_err();
    assert!(matches!(missing, AppError::NotFound { .. }));
    let ghost = kas_domain::AttachmentId::from_uuid(Uuid::from_u128(5));
    let err = fx
        .service
        .begin_download(DownloadSource::Attachment(ghost))
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "attachment",
            ..
        }
    ));
}

#[tokio::test]
async fn offset_past_the_end_is_validation_and_idle_downloads_expire() {
    let fx = fixture().await;
    let root = fx.project.root().to_path_buf();
    fx.files.put_dir(root.join("docs"));
    fx.files.put_file(root.join("docs/a.txt"), b"abc");
    let request = || DownloadSource::ProjectPath {
        project: fx.project.id(),
        path: "docs".into(),
    };
    let info = fx.service.begin_download(request()).await.unwrap();
    let err = fx
        .service
        .download_chunk(info.download, 99)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));

    fx.clock.advance(std::time::Duration::from_hours(25));
    let next = fx.service.begin_download(request()).await.unwrap();
    let gone = fx
        .service
        .download_chunk(info.download, 0)
        .await
        .unwrap_err();
    assert!(matches!(gone, AppError::NotFound { .. }));
    assert_eq!(read_all(&fx, next.download, 3).await, b"abc");
}

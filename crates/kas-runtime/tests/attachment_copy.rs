//! Copying an unpacked attachment into a repo folder.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::AttachmentFiles;
use kas_domain::AttachmentId;
use kas_runtime::FsAttachmentFiles;
use uuid::Uuid;

struct CopyFx {
    _store: tempfile::TempDir,
    files: FsAttachmentFiles,
    project: kas_domain::ProjectId,
    repo: tempfile::TempDir,
}

impl CopyFx {
    fn open() -> Self {
        let store = tempfile::tempdir().expect("store");
        Self {
            files: FsAttachmentFiles::new(store.path()).expect("files"),
            project: kas_domain::ProjectId::from_uuid(Uuid::from_u128(42)),
            repo: tempfile::tempdir().expect("repo"),
            _store: store,
        }
    }

    async fn unpack_bytes(&self, archive: &str, id: AttachmentId, zip: Vec<u8>) {
        let packed = self
            .files
            .store_bytes(self.project, archive, &zip)
            .await
            .unwrap();
        self.files
            .unpack(self.project, &packed.sha256, archive, id)
            .await
            .unwrap();
    }
}

fn zip_entry(path: &str, body: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    archive
        .start_file(path, zip::write::SimpleFileOptions::default())
        .expect("entry");
    archive.write_all(body).expect("body");
    archive.finish().expect("zip").into_inner()
}

fn aid(n: u128) -> AttachmentId {
    AttachmentId::from_uuid(Uuid::from_u128(n))
}

#[tokio::test]
async fn copy_unpacked_writes_nested_files_and_refuses_existing_or_symlink() {
    let fx = CopyFx::open();
    fx.unpack_bytes(
        "pack.zip",
        aid(21),
        zip_entry("nested/readme.txt", b"hello-copy"),
    )
    .await;
    let target = std::path::Path::new("out/assets");
    assert!(!fx.files.target_exists(fx.repo.path(), target));
    let summary = fx
        .files
        .copy_unpacked(fx.project, aid(21), fx.repo.path(), target, false)
        .await
        .unwrap();
    assert_eq!((summary.files, summary.bytes), (1, 10));
    let dest = fx.repo.path().join(target);
    assert_eq!(
        std::fs::read(dest.join("nested/readme.txt")).unwrap(),
        b"hello-copy"
    );
    assert!(fx.files.target_exists(fx.repo.path(), target));
    let refused = fx
        .files
        .copy_unpacked(fx.project, aid(21), fx.repo.path(), target, false)
        .await
        .unwrap_err();
    assert!(matches!(
        refused,
        kas_app::AppError::Validation(ref message) if message == "Target folder already exists"
    ));
    fx.unpack_bytes(
        "again.zip",
        aid(22),
        zip_entry("nested/readme.txt", b"replaced!!"),
    )
    .await;
    fx.files
        .copy_unpacked(fx.project, aid(22), fx.repo.path(), target, true)
        .await
        .unwrap();
    assert_eq!(
        std::fs::read(dest.join("nested/readme.txt")).unwrap(),
        b"replaced!!"
    );

    let unpack = fx.files.unpack_dir(fx.project, aid(23));
    std::fs::create_dir_all(&unpack).unwrap();
    std::fs::write(unpack.join("ok.txt"), b"ok").unwrap();
    std::os::unix::fs::symlink("ok.txt", unpack.join("jump")).unwrap();
    let link_err = fx
        .files
        .copy_unpacked(
            fx.project,
            aid(23),
            fx.repo.path(),
            std::path::Path::new("linked"),
            false,
        )
        .await
        .unwrap_err();
    assert!(matches!(link_err, kas_app::AppError::Validation(_)));
    assert!(!fx.repo.path().join("linked").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn copy_refuses_link_in_target_path_and_inside_overwrite() {
    let fx = CopyFx::open();
    fx.unpack_bytes("pack.zip", aid(31), zip_entry("readme.txt", b"payload"))
        .await;
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), fx.repo.path().join("docs")).unwrap();
    let path_err = fx
        .files
        .copy_unpacked(
            fx.project,
            aid(31),
            fx.repo.path(),
            std::path::Path::new("docs/x"),
            false,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        path_err,
        kas_app::AppError::Validation(ref message) if message == "Target path goes through a link"
    ));
    assert!(!outside.path().join("x").exists());

    fx.unpack_bytes(
        "nest.zip",
        aid(34),
        zip_entry("nested/readme.txt", b"payload"),
    )
    .await;
    let dest = fx.repo.path().join("keep");
    std::fs::create_dir_all(&dest).unwrap();
    std::os::unix::fs::symlink(outside.path(), dest.join("nested")).unwrap();
    let overwrite_err = fx
        .files
        .copy_unpacked(
            fx.project,
            aid(34),
            fx.repo.path(),
            std::path::Path::new("keep"),
            true,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        overwrite_err,
        kas_app::AppError::Validation(ref message) if message == "Target path goes through a link"
    ));
    assert!(std::fs::read_dir(outside.path()).unwrap().next().is_none());
}

#[tokio::test]
async fn copy_refuses_git_entry_at_any_depth() {
    let fx = CopyFx::open();
    let unpack = fx.files.unpack_dir(fx.project, aid(32));
    std::fs::create_dir_all(unpack.join("nested/.GIT")).unwrap();
    std::fs::write(unpack.join("nested/.GIT/config"), b"x").unwrap();
    let err = fx
        .files
        .copy_unpacked(
            fx.project,
            aid(32),
            fx.repo.path(),
            std::path::Path::new("into"),
            false,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        kas_app::AppError::Validation(ref message) if message.contains(".git")
    ));
    assert!(!fx.repo.path().join("into").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn copy_error_midway_leaves_no_target_folder() {
    let fx = CopyFx::open();
    let unpack = fx.files.unpack_dir(fx.project, aid(33));
    std::fs::create_dir_all(&unpack).unwrap();
    std::fs::write(unpack.join("ok.txt"), b"ok").unwrap();
    std::os::unix::fs::symlink("ok.txt", unpack.join("jump")).unwrap();
    let _ = fx
        .files
        .copy_unpacked(
            fx.project,
            aid(33),
            fx.repo.path(),
            std::path::Path::new("fresh"),
            false,
        )
        .await
        .unwrap_err();
    assert!(!fx.repo.path().join("fresh").exists());
    let leftovers: Vec<_> = std::fs::read_dir(fx.repo.path())
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(".tmp-copy-"))
        })
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

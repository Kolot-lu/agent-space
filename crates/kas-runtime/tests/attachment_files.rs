//! `FsAttachmentFiles` store, copy, read and temp-file cleanup.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AppError, AttachmentFiles};
use kas_domain::{AttachmentId, ProjectId};
use kas_runtime::FsAttachmentFiles;
use std::io::Write;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn files() -> (tempfile::TempDir, FsAttachmentFiles) {
    let dir = tempfile::tempdir().expect("temp");
    let files = FsAttachmentFiles::new(dir.path()).expect("files");
    (dir, files)
}

fn project_id() -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(42))
}

fn leftover_temps(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    collect_temps(root, &mut found);
    found
}

fn collect_temps(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_temps(&path, found);
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(".tmp-"))
        {
            found.push(path);
        }
    }
}

#[tokio::test]
async fn store_bytes_writes_and_dedupes() {
    let (dir, files) = files();
    let project = project_id();
    let first = files.store_bytes(project, "a.txt", b"hello").await.unwrap();
    let second = files.store_bytes(project, "a.txt", b"hello").await.unwrap();
    assert_eq!(first.sha256, second.sha256);
    assert_eq!(
        first.sha256,
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
    assert_eq!(first.size, 5);
    let path = files.path(project, &first.sha256, "a.txt");
    assert_eq!(std::fs::read(&path).unwrap(), b"hello");
    assert_eq!(leftover_temps(dir.path()), Vec::<std::path::PathBuf>::new());
}

#[tokio::test]
async fn store_copy_hash_equals_store_bytes_hash() {
    let (_dir, files) = files();
    let project = project_id();
    let src_dir = tempfile::tempdir().unwrap();
    let source = src_dir.path().join("copy.txt");
    std::fs::write(&source, b"payload").unwrap();
    let copied = files.store_copy(project, &source).await.unwrap();
    let stored = files
        .store_bytes(project, "copy.txt", b"payload")
        .await
        .unwrap();
    assert_eq!(copied.sha256, stored.sha256);
    assert_eq!(copied.size, stored.size);
}

#[tokio::test]
async fn read_round_trip_and_no_temp_files() {
    let (dir, files) = files();
    let project = project_id();
    let stored = files.store_bytes(project, "b.txt", b"round").await.unwrap();
    let bytes = files.read(project, &stored.sha256, "b.txt").await.unwrap();
    assert_eq!(bytes, b"round");
    assert_eq!(leftover_temps(dir.path()), Vec::<std::path::PathBuf>::new());
}

fn zip_bytes(name: &str, data: &[u8]) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(name, SimpleFileOptions::default())
        .expect("start");
    zip.write_all(data).expect("write");
    zip.finish().expect("finish").into_inner()
}

fn tar_gz_bytes(name: &str, data: &[u8]) -> Vec<u8> {
    let dir = tempfile::tempdir().expect("temp");
    let file = dir.path().join(name);
    std::fs::write(&file, data).expect("write");
    let mut builder = tar::Builder::new(Vec::new());
    builder.append_path_with_name(&file, name).expect("append");
    let packed = builder.into_inner().expect("tar");
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(&packed).expect("gzip");
    encoder.finish().expect("gz")
}

fn zero_zip_bytes(size: usize) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("zeros.bin", options).expect("start");
    zip.write_all(&vec![0_u8; size]).expect("zeros");
    zip.finish().expect("finish").into_inner()
}

fn zip_with_symlink() -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .system(zip::System::Unix)
        .external_attributes(0o120_777 << 16);
    zip.start_file("jump", options).expect("symlink");
    zip.write_all(b"target").expect("target");
    zip.finish().expect("finish").into_inner()
}

#[tokio::test]
async fn unpacks_zip_and_tar_gz_into_unpack_dir() {
    let (_dir, files) = files();
    let project = project_id();
    let zip = files
        .store_bytes(project, "pack.zip", &zip_bytes("readme.txt", b"hi"))
        .await
        .unwrap();
    let zip_id = AttachmentId::from_uuid(Uuid::from_u128(7));
    let summary = files
        .unpack(project, &zip.sha256, "pack.zip", zip_id)
        .await
        .unwrap();
    assert_eq!(summary.files, 1);
    let dest = files.unpack_dir(project, zip_id);
    assert_eq!(std::fs::read(dest.join("readme.txt")).unwrap(), b"hi");
    assert!(files.is_unpacked(project, zip_id));

    let tar = files
        .store_bytes(project, "pack.tar.gz", &tar_gz_bytes("notes.txt", b"tar"))
        .await
        .unwrap();
    let tar_id = AttachmentId::from_uuid(Uuid::from_u128(8));
    files
        .unpack(project, &tar.sha256, "pack.tar.gz", tar_id)
        .await
        .unwrap();
    assert_eq!(
        std::fs::read(files.unpack_dir(project, tar_id).join("notes.txt")).unwrap(),
        b"tar"
    );
}

#[tokio::test]
async fn unpack_rejects_text_escape_and_lists_symlink() {
    let (_dir, files) = files();
    let project = project_id();
    let text = files
        .store_bytes(project, "notes.txt", b"hello")
        .await
        .unwrap();
    let text_err = files
        .unpack(
            project,
            &text.sha256,
            "notes.txt",
            AttachmentId::from_uuid(Uuid::from_u128(9)),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        text_err,
        AppError::Validation(ref message) if message == "Not an archive (zip, tar or tar.gz)"
    ));

    let evil = files
        .store_bytes(project, "evil.zip", &zip_bytes("../escape.txt", b"nope"))
        .await
        .unwrap();
    let evil_id = AttachmentId::from_uuid(Uuid::from_u128(10));
    let escape_err = files
        .unpack(project, &evil.sha256, "evil.zip", evil_id)
        .await
        .unwrap_err();
    assert!(matches!(
        escape_err,
        AppError::Validation(ref message)
            if message == "Archive refused: entry path leaves the folder: ../escape.txt"
    ));
    assert!(!files.unpack_dir(project, evil_id).exists());

    let bomb = files
        .store_bytes(project, "bomb.zip", &zero_zip_bytes(1024 * 1024))
        .await
        .unwrap();
    let bomb_id = AttachmentId::from_uuid(Uuid::from_u128(12));
    let ratio_err = files
        .unpack(project, &bomb.sha256, "bomb.zip", bomb_id)
        .await
        .unwrap_err();
    assert!(matches!(
        ratio_err,
        AppError::Validation(ref message)
            if message == "Archive refused: compression ratio over 200"
    ));
    assert!(!files.unpack_dir(project, bomb_id).exists());

    let linked = files
        .store_bytes(project, "link.zip", &zip_with_symlink())
        .await
        .unwrap();
    let link_id = AttachmentId::from_uuid(Uuid::from_u128(11));
    let summary = files
        .unpack(project, &linked.sha256, "link.zip", link_id)
        .await
        .unwrap();
    assert_eq!(summary.skipped, vec!["jump (symlink)".to_owned()]);
    assert!(!files.unpack_dir(project, link_id).join("jump").exists());
}

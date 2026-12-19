//! `FsAttachmentFiles` store, copy, read and temp-file cleanup.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::AttachmentFiles;
use kas_domain::ProjectId;
use kas_runtime::FsAttachmentFiles;
use uuid::Uuid;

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

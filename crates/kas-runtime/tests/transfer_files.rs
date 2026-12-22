//! `FsTransferFiles`: append with truncate, commit by rename, zip, path resolution, sweep.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AppError, TransferFiles};
use kas_domain::ProjectId;
use kas_runtime::FsTransferFiles;
use std::path::Path;
use std::time::Duration;
use uuid::Uuid;

fn files() -> (tempfile::TempDir, FsTransferFiles) {
    let dir = tempfile::tempdir().expect("temp");
    let files = FsTransferFiles::new(dir.path()).expect("files");
    (dir, files)
}

fn project() -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(42))
}

#[tokio::test]
async fn append_cuts_a_stale_tail_before_writing() {
    let (_dir, files) = files();
    let id = Uuid::from_u128(1).to_string();
    assert_eq!(files.part_len(project(), &id).await.unwrap(), 0);
    files
        .append_part(project(), &id, 0, b"hello")
        .await
        .unwrap();
    files.append_part(project(), &id, 5, b" wor").await.unwrap();
    // The persisted count says 5 although 9 bytes are on disk: the tail is overwritten.
    files
        .append_part(project(), &id, 5, b" world")
        .await
        .unwrap();
    let path = files.part_path(project(), &id);
    assert_eq!(std::fs::read(&path).unwrap(), b"hello world");
    assert_eq!(files.part_len(project(), &id).await.unwrap(), 11);

    let err = files
        .append_part(project(), &id, 50, b"x")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Conflict(_)));
}

#[tokio::test]
async fn commit_renames_the_part_and_dedupes_a_race() {
    let (dir, files) = files();
    let id = Uuid::from_u128(2).to_string();
    files
        .append_part(project(), &id, 0, b"payload")
        .await
        .unwrap();
    let dest = dir.path().join("store/abc/file.bin");
    files.commit_part(project(), &id, &dest).await.unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"payload");
    assert!(!files.part_path(project(), &id).exists());

    let other = Uuid::from_u128(3).to_string();
    files
        .append_part(project(), &other, 0, b"payload")
        .await
        .unwrap();
    files.commit_part(project(), &other, &dest).await.unwrap();
    assert!(!files.part_path(project(), &other).exists());
    assert_eq!(std::fs::read(&dest).unwrap(), b"payload");

    let err = files
        .commit_part(project(), &other, &dest)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound { .. }));
}

#[tokio::test]
async fn hash_and_ranged_reads_stream_the_file() {
    let (dir, files) = files();
    let path = dir.path().join("big.bin");
    let bytes: Vec<u8> = (0..200_000_u32)
        .map(|n| u8::try_from(n % 251).unwrap())
        .collect();
    std::fs::write(&path, &bytes).unwrap();
    let stored = files.hash_file(&path).await.unwrap();
    assert_eq!(stored.size, 200_000);
    assert_eq!(stored.sha256.len(), 64);
    assert_eq!(
        files.read_range(&path, 10, 5).await.unwrap(),
        &bytes[10..15]
    );
    assert_eq!(
        files.read_range(&path, 199_998, 100).await.unwrap(),
        &bytes[199_998..]
    );
    assert_eq!(files.read_range(&path, 300_000, 10).await.unwrap().len(), 0);
    let missing = files.hash_file(&dir.path().join("none")).await.unwrap_err();
    assert!(matches!(missing, AppError::NotFound { .. }));
}

fn tree(root: &Path) {
    std::fs::create_dir_all(root.join("docs/deep")).unwrap();
    std::fs::write(root.join("docs/a.txt"), b"abc").unwrap();
    std::fs::write(root.join("docs/deep/b.txt"), b"defg").unwrap();
    std::fs::write(root.join("outside.txt"), b"secret").unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn zip_skips_symlinks_and_keeps_files_and_folders() {
    use std::io::Read;
    let (dir, files) = files();
    let root = dir.path().join("proj");
    tree(&root);
    std::os::unix::fs::symlink(root.join("outside.txt"), root.join("docs/link.txt")).unwrap();
    let docs = root.join("docs");
    let summary = files
        .zip_dir(project(), "d.zip", &docs, 1 << 20)
        .await
        .unwrap();
    assert_eq!((summary.files, summary.skipped_links), (2, 1));
    let part = files.part_path(project(), "d.zip");
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&part).unwrap()).unwrap();
    let mut names: Vec<String> = (0..archive.len())
        .map(|index| {
            archive
                .by_index(index)
                .unwrap()
                .name()
                .unwrap()
                .into_owned()
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["docs/", "docs/a.txt", "docs/deep/", "docs/deep/b.txt"]
    );
    let mut text = String::new();
    archive
        .by_name("docs/deep/b.txt")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "defg");
}

#[tokio::test]
async fn zip_over_the_limit_is_refused_and_leaves_no_part() {
    let (dir, files) = files();
    let root = dir.path().join("proj");
    tree(&root);
    let err = files
        .zip_dir(project(), "d.zip", &root.join("docs"), 5)
        .await
        .unwrap_err();
    assert!(matches!(&err, AppError::Validation(m) if m.contains("too large")));
    assert!(!files.part_path(project(), "d.zip").exists());
}

#[tokio::test]
async fn resolve_stays_inside_the_root() {
    let (dir, files) = files();
    let root = dir.path().join("proj");
    tree(&root);
    let file = files.resolve_in_root(&root, "docs/a.txt").await.unwrap();
    assert!(!file.is_dir && file.path.ends_with("docs/a.txt"));
    assert!(files.resolve_in_root(&root, "docs").await.unwrap().is_dir);
    assert!(files.resolve_in_root(&root, "").await.unwrap().is_dir);
    assert!(
        files
            .resolve_in_root(&root, "docs/../docs/a.txt")
            .await
            .is_ok()
    );

    for bad in ["../outside.txt", "docs/../../x", "/etc/hosts"] {
        let err = files.resolve_in_root(&root, bad).await.unwrap_err();
        assert!(
            matches!(&err, AppError::Validation(m) if m == "Path is outside the project"),
            "{bad}: {err:?}"
        );
    }
    let missing = files.resolve_in_root(&root, "nope").await.unwrap_err();
    assert!(matches!(missing, AppError::NotFound { .. }));
}

#[cfg(unix)]
#[tokio::test]
async fn resolve_refuses_links_that_leave_the_root() {
    let (dir, files) = files();
    let root = dir.path().join("proj");
    std::fs::create_dir_all(&root).unwrap();
    let outside = dir.path().join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("key.txt"), b"k").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("jump")).unwrap();
    std::os::unix::fs::symlink(outside.join("key.txt"), root.join("key")).unwrap();
    for bad in ["jump", "jump/key.txt", "key"] {
        let err = files.resolve_in_root(&root, bad).await.unwrap_err();
        assert!(
            matches!(&err, AppError::Validation(m) if m.contains("outside")),
            "{bad}"
        );
    }
}

#[tokio::test]
async fn sweep_removes_only_old_zip_parts() {
    let (dir, files) = files();
    let root = dir.path().join("proj");
    tree(&root);
    files
        .zip_dir(project(), "old.zip", &root.join("docs"), 1 << 20)
        .await
        .unwrap();
    let keep = Uuid::from_u128(9).to_string();
    files.append_part(project(), &keep, 0, b"x").await.unwrap();
    assert_eq!(files.sweep_zips(Duration::from_hours(24)).await.unwrap(), 0);
    assert_eq!(files.sweep_zips(Duration::ZERO).await.unwrap(), 1);
    assert!(!files.part_path(project(), "old.zip").exists());
    assert!(files.part_path(project(), &keep).exists());
}

#[tokio::test]
async fn part_names_cannot_escape() {
    let (_dir, files) = files();
    let err = files
        .append_part(project(), "../evil", 0, b"x")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));
}

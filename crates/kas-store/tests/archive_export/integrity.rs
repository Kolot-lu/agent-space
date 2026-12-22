#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::support::*;
use kas_app::{ArchiveOptions, ArchiveSource};
use kas_store::ArchiveReader;

#[tokio::test(flavor = "multi_thread")]
async fn tampered_entity_file_is_refused_by_name() {
    let seeded = seed().await;
    let (manifest, path) = export(&seeded, ArchiveOptions::default()).await;
    let out = tempfile::tempdir().expect("out");
    unzip(&path, out.path());
    let tasks = out
        .path()
        .join(&manifest.projects[0].dir)
        .join("tasks.jsonl");
    let mut text = std::fs::read_to_string(&tasks).expect("tasks");
    text.push('\n');
    std::fs::write(&tasks, text).expect("tamper");
    let err = ArchiveReader::new()
        .verify(out.path(), &manifest)
        .await
        .expect_err("mismatch");
    assert!(err.to_string().contains("tasks.jsonl"), "{err}");
}

#[tokio::test(flavor = "multi_thread")]
async fn manifest_paths_must_stay_inside_the_directory() {
    let seeded = seed().await;
    let (mut manifest, path) = export(&seeded, ArchiveOptions::default()).await;
    let out = tempfile::tempdir().expect("out");
    unzip(&path, out.path());
    let entry = manifest.projects[0].entities["tasks.jsonl"].clone();
    manifest.projects[0]
        .entities
        .insert("../outside.jsonl".into(), entry);
    let err = ArchiveReader::new()
        .verify(out.path(), &manifest)
        .await
        .expect_err("unsafe");
    assert!(err.to_string().contains("unsafe path"), "{err}");
}

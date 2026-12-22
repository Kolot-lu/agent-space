#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::support::*;
use kas_app::{ArchiveOptions, ArchiveSource, TaskRepo};
use kas_domain::ProjectId;
use kas_store::ArchiveReader;
use std::collections::BTreeSet;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread")]
async fn export_reads_back_with_counts_and_checksums() {
    let seeded = seed().await;
    let (manifest, path) = export(&seeded, all()).await;
    let out = tempfile::tempdir().expect("out");
    unzip(&path, out.path());
    let reader = ArchiveReader::new();
    let read = reader.read_manifest(out.path()).await.expect("manifest");
    assert_eq!(read, manifest);
    reader.verify(out.path(), &read).await.expect("verify");
    let entry = &read.projects[0];
    assert_eq!(entry.entities["tasks.jsonl"].rows, 1);
    assert_eq!(entry.entities["history/agents.jsonl"].rows, 1);
    assert_eq!(entry.entities["history/messages.jsonl"].rows, 1);
    let scan = reader.scan_project(out.path(), entry).await.expect("scan");
    assert_eq!(scan.project["name"], "Archive Demo");
    assert_eq!(
        scan.project["repos"][0]["remote"],
        "https://example.com/demo/core.git"
    );
    assert_eq!(scan.versions["tasks.jsonl"], 1);
    let names: BTreeSet<_> = scan.secret_refs.iter().cloned().collect();
    assert!(names.contains("API_TOKEN"), "{names:?}");
    let tasks =
        std::fs::read_to_string(out.path().join(&entry.dir).join("tasks.jsonl")).expect("tasks");
    let line: serde_json::Value =
        serde_json::from_str(tasks.lines().next().expect("line")).expect("json");
    let stored = store_task_json(&seeded).await;
    assert_eq!(line["v"], 1);
    assert_eq!(line["data"], stored);
}

async fn store_task_json(seeded: &Seeded) -> serde_json::Value {
    let project = ProjectId::from_uuid(Uuid::from_u128(PROJECT));
    let tasks = seeded
        .store
        .tasks()
        .list_by_project(project)
        .await
        .expect("tasks");
    serde_json::to_value(&tasks[0]).expect("json")
}

#[tokio::test(flavor = "multi_thread")]
async fn sections_follow_the_options() {
    let seeded = seed().await;
    let (core, _) = export(&seeded, ArchiveOptions::default()).await;
    let files: Vec<_> = core.projects[0].entities.keys().cloned().collect();
    assert!(files.contains(&"tasks.jsonl".to_owned()));
    assert!(
        files
            .iter()
            .all(|f| !f.starts_with("history/") && !f.starts_with("index/"))
    );
    let (full, _) = export(&seeded, all()).await;
    let files: Vec<_> = full.projects[0].entities.keys().cloned().collect();
    assert!(files.iter().any(|f| f.starts_with("history/")));
    assert!(files.iter().any(|f| f.starts_with("index/")));
}

#[tokio::test(flavor = "multi_thread")]
async fn tables_outside_the_format_are_absent() {
    let seeded = seed().await;
    let (manifest, path) = export(&seeded, all()).await;
    let allowed = [
        "project.json",
        "tasks.jsonl",
        "reports.jsonl",
        "task_reviews.jsonl",
        "plan_nodes.jsonl",
        "plan_edges.jsonl",
        "plan_phases.jsonl",
        "rules.jsonl",
        "memory_records.jsonl",
        "mcp_servers.jsonl",
        "skills.jsonl",
        "secrets.jsonl",
        "attachments.jsonl",
    ];
    for file in manifest.projects[0].entities.keys() {
        assert!(
            allowed.contains(&file.as_str())
                || file.starts_with("history/")
                || file.starts_with("index/"),
            "unexpected {file}"
        );
    }
    let out = tempfile::tempdir().expect("out");
    unzip(&path, out.path());
    let dir = out.path().join(&manifest.projects[0].dir);
    for file in manifest.projects[0].entities.keys() {
        let text = std::fs::read_to_string(dir.join(file)).expect("read");
        assert!(!text.contains(NEVER), "{file} carries a never-exported row");
    }
}

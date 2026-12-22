//! A failing project leaves nothing behind; the upgrader chain runs per row.

use crate::harness::*;
use crate::support::{PROJECT, all, seed};
use kas_app::ports::{ArchiveImport, ProjectImported, WriteMode};
use kas_app::{AppResult, ArchiveOptions, UpgradeStep, run_chain, upgrade_row};
use serde_json::{Value, json};
use std::path::Path;

fn corrupt(dir: &Path, manifest: &kas_app::ArchiveManifest, file: &str) {
    let path = dir.join(&manifest.projects[0].dir).join(file);
    let mut text = std::fs::read_to_string(&path).expect("read");
    text.push_str("{\"v\":1,\"data\":{\"bogus\":true}}\n");
    std::fs::write(path, text).expect("write");
}

/// Replaces from a copy of the archive whose questions file has a bad row.
async fn import_corrupted(exported: &Exported) -> AppResult<ProjectImported> {
    let (manifest, out) = (&exported.manifest, exported.out.path());
    corrupt(out, manifest, "history/questions.jsonl");
    restorer(&exported.seeded)
        .import_project(
            out,
            &manifest.projects[0],
            &plan(&exported.seeded, WriteMode::Replace, manifest.options),
        )
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_import_writes_nothing() {
    let exported = exported(all()).await;
    let seeded = &exported.seeded;
    wipe(seeded).await;
    assert!(import_corrupted(&exported).await.is_err());
    for (table, rows) in dump(seeded, &uid(PROJECT)) {
        assert!(rows.is_empty(), "{table} kept rows of a failed import");
    }
    assert!(!work_repo(seeded).join(".kas").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_replace_keeps_the_old_project() {
    let exported = exported(all()).await;
    assert!(import_corrupted(&exported).await.is_err());
    assert_eq!(dump(&exported.seeded, &uid(PROJECT)), exported.before);
}

fn rename_name_to_title(mut row: Value) -> Value {
    if let Some(object) = row.as_object_mut()
        && let Some(name) = object.remove("name")
    {
        object.insert("title".to_owned(), name);
    }
    row
}

fn fake_chain(file: &str, version: u32, row: Value) -> AppResult<Value> {
    if file == "tasks.jsonl" {
        let steps = [UpgradeStep {
            from: 0,
            run: |row| Ok(rename_name_to_title(row)),
        }];
        return run_chain(&steps, version, 1, row);
    }
    upgrade_row(file, version, row)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_upgrader_chain_runs_on_import() {
    let seeded = seed().await;
    let before = dump(&seeded, &uid(PROJECT))["tasks"].clone();
    let (manifest, out) = export_unpacked(&seeded, None, ArchiveOptions::default()).await;
    let path = out
        .path()
        .join(&manifest.projects[0].dir)
        .join("tasks.jsonl");
    let old: Vec<String> = std::fs::read_to_string(&path)
        .expect("tasks")
        .lines()
        .map(|line| {
            let mut row: Value = serde_json::from_str(line).expect("row");
            let title = row["data"]["title"].take();
            row["data"]
                .as_object_mut()
                .expect("object")
                .insert("name".into(), title);
            row["v"] = json!(0);
            row.to_string()
        })
        .collect();
    std::fs::write(&path, old.join("\n") + "\n").expect("write");
    wipe(&seeded).await;
    let importer = restorer(&seeded).with_upgrader(fake_chain);
    importer
        .import_project(
            out.path(),
            &manifest.projects[0],
            &plan(&seeded, WriteMode::Replace, manifest.options),
        )
        .await
        .expect("import");
    assert_eq!(dump(&seeded, &uid(PROJECT))["tasks"], before);
}

//! MCP storage and workspace tools over HTTP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::fixture;
use crate::common::http::{call_coord_tool, call_worker_tool};
use kas_app::ScanSnapshot;
use kas_app::testing::scanned;
use kas_domain::StorageItemKind;

#[tokio::test]
async fn get_storage_returns_short_text() {
    let fx = fixture("kas-mcp-storage-get").await;
    plant_free(&fx, 50);
    fx.storage.scan_now(fx.project_id).await.expect("scan");
    let text = call_coord_tool(&fx, "get_storage", "{}").await;
    assert!(text.contains("total="), "{text}");
    assert!(text.contains("free="), "{text}");
    assert!(text.contains("scratch"), "{text}");
}

#[tokio::test]
async fn agent_cleanup_on_keep_needs_approval() {
    let fx = fixture("kas-mcp-storage-keep").await;
    plant_keep_worktree(&fx);
    fx.storage.scan_now(fx.project_id).await.expect("scan");
    let id = fx
        .storage
        .cached_report(fx.project_id)
        .expect("cached")
        .items[0]
        .id
        .to_string();
    let text = call_worker_tool(&fx, "cleanup_storage", &format!(r#"{{"items":["{id}"]}}"#)).await;
    assert!(text.contains("needs_approval="), "{text}");
    assert!(text.contains(&id), "{text}");
    assert_eq!(
        fx.storage_scanner.removed(),
        Vec::<std::path::PathBuf>::new(),
        "{text}"
    );
    let report = call_worker_tool(&fx, "get_storage", "{}").await;
    assert!(report.contains("(waiting for user approval)"), "{report}");
}

#[tokio::test]
async fn request_workspace_is_under_zone_and_idempotent() {
    let fx = fixture("kas-mcp-storage-ws").await;
    let first = call_worker_tool(&fx, "request_workspace", "{}").await;
    let zone = fx.project_root.join(".kas");
    let shown = std::path::Path::new(first.lines().next().expect("path"));
    // Project roots are stored canonical (verbatim prefix and long names on Windows).
    let zone = std::fs::canonicalize(&zone).expect("zone exists");
    let shown = std::fs::canonicalize(shown).expect("workspace exists");
    assert!(shown.starts_with(&zone), "{first}");
    assert!(
        first.contains("work in this path; your session was not restarted"),
        "{first}"
    );
    let second = call_worker_tool(&fx, "request_workspace", "{}").await;
    let first_path = first.lines().next().expect("path");
    assert!(second.starts_with(first_path), "{second}");
}

#[tokio::test]
async fn release_and_sync_workspace() {
    let fx = fixture("kas-mcp-storage-sync").await;
    let requested = call_worker_tool(&fx, "request_workspace", "{}").await;
    assert!(requested.contains("work in this path"), "{requested}");
    let synced = call_worker_tool(&fx, "sync_workspace", "{}").await;
    assert!(synced.contains(": up_to_date"), "{synced}");
    let released = call_worker_tool(&fx, "release_workspace", "{}").await;
    assert!(released.starts_with("released "), "{released}");
}

fn plant_free(fx: &crate::common::fixture::Fixture, bytes: u64) {
    let abs = fx.project_root.join(".kas").join("scratch");
    fx.storage_scanner.set_snapshot(ScanSnapshot {
        items: vec![scanned(StorageItemKind::Other, "scratch", abs, bytes)],
        volume_free_bytes: 4,
        volume_total_bytes: 8,
    });
}

fn plant_keep_worktree(fx: &crate::common::fixture::Fixture) {
    let abs = fx
        .project_root
        .join(".kas")
        .join("worktrees")
        .join("worker")
        .join("repo");
    let mut node = scanned(StorageItemKind::Worktree, "worktrees/worker/repo", abs, 200);
    node.dirty = true;
    fx.storage_scanner.set_snapshot(ScanSnapshot {
        items: vec![node],
        volume_free_bytes: 4,
        volume_total_bytes: 8,
    });
}

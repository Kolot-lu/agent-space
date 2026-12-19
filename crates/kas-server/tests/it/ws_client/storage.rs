//! `/ui` storage report, cleanup and live event.

use super::*;
use kas_app::ScanSnapshot;
use kas_app::testing::scanned;
use kas_domain::{Actor, AgentId, CleanupRequest as DomainCleanup, StorageItemId, StorageItemKind};
use kas_protocol::{CleanupRequest, Event};
use std::time::Duration;

#[tokio::test]
async fn get_storage_returns_cached_report_shape() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let project = create_project(&mut ws, "Store", path.clone()).await;
    plant_free_item(&harness, &path, 128);
    scan_project(&harness, &project).await;

    send_request(
        &mut ws,
        RequestId(10),
        Command::GetStorage {
            project_id: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Storage { report },
    } = expect_success(&mut ws, RequestId(10)).await
    else {
        panic!("expected Storage");
    };
    assert_eq!(report.project_id, project);
    assert!(!report.scanning);
    assert_eq!(report.items.len(), 1);
    assert_eq!(report.items[0].rel_path, "scratch");
    assert_eq!(report.items[0].bytes, 128);
    assert_eq!(report.free_bytes, 128);
}

#[tokio::test]
async fn cleanup_storage_removes_a_free_item() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let project = create_project(&mut ws, "Store", path.clone()).await;
    plant_free_item(&harness, &path, 64);
    scan_project(&harness, &project).await;
    let item_id = cached_item_id(&harness, &project);

    send_request(
        &mut ws,
        RequestId(11),
        Command::CleanupStorage {
            project_id: project,
            request: CleanupRequest::Item {
                item: item_id.clone(),
            },
            confirmed: false,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Cleanup { outcome },
    } = expect_success(&mut ws, RequestId(11)).await
    else {
        panic!("expected Cleanup");
    };
    assert_eq!(outcome.removed, vec![item_id]);
    assert_ne!(
        harness.storage_scanner.removed(),
        Vec::<std::path::PathBuf>::new()
    );
}

#[tokio::test]
async fn cleanup_keep_worktree_without_confirmed_is_refused() {
    let (mut ws, harness, _git, project, item_id) = scanned_keep().await;

    send_request(
        &mut ws,
        RequestId(12),
        Command::CleanupStorage {
            project_id: project,
            request: CleanupRequest::Item { item: item_id },
            confirmed: false,
        },
    )
    .await;
    let Outcome::Failure { error } = expect_success(&mut ws, RequestId(12)).await else {
        panic!("expected validation failure");
    };
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(
        harness.storage_scanner.removed(),
        Vec::<std::path::PathBuf>::new()
    );
}

#[tokio::test]
async fn get_storage_includes_approval_requested_by() {
    let (mut ws, harness, _git, project, item_id) = scanned_keep().await;
    let project_id = project.as_str().parse().expect("project id");
    let agent = AgentId::from_uuid(uuid::Uuid::from_u128(7));
    harness
        .storage
        .cleanup(
            project_id,
            DomainCleanup::Item(item_id.parse::<StorageItemId>().expect("item id")),
            Actor::Agent(agent),
            false,
        )
        .await
        .expect("agent cleanup");

    send_request(
        &mut ws,
        RequestId(13),
        Command::GetStorage {
            project_id: project,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Storage { report },
    } = expect_success(&mut ws, RequestId(13)).await
    else {
        panic!("expected Storage");
    };
    assert_eq!(
        report.items[0].approval_requested_by,
        Some(kas_protocol::AgentId::new(agent.to_string()))
    );
}

async fn scanned_keep() -> (
    kas_server::testing::WsStream,
    UiHarness,
    tempfile::TempDir,
    kas_protocol::ProjectId,
    String,
) {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let project = create_project(&mut ws, "Store", path.clone()).await;
    plant_dirty_worktree(&harness, &path);
    scan_project(&harness, &project).await;
    let item_id = cached_item_id(&harness, &project);
    (ws, harness, git, project, item_id)
}

#[tokio::test]
async fn storage_changed_reaches_ui_client() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let project = create_project(&mut ws, "Store", path.clone()).await;
    plant_free_item(&harness, &path, 8);
    scan_project(&harness, &project).await;
    let event = recv_until_storage_changed(&mut ws).await;
    assert_eq!(
        event,
        Event::StorageChanged {
            project_id: project
        }
    );
}

fn plant_free_item(harness: &UiHarness, project_root: &str, bytes: u64) {
    let abs = std::path::PathBuf::from(project_root)
        .join(".kas")
        .join("scratch");
    harness.storage_scanner.set_snapshot(ScanSnapshot {
        items: vec![scanned(StorageItemKind::Other, "scratch", abs, bytes)],
        volume_free_bytes: 9,
        volume_total_bytes: 10,
    });
}

fn plant_dirty_worktree(harness: &UiHarness, project_root: &str) {
    let abs = std::path::PathBuf::from(project_root)
        .join(".kas")
        .join("worktrees")
        .join("worker")
        .join("repo");
    let mut node = scanned(StorageItemKind::Worktree, "worktrees/worker/repo", abs, 200);
    node.dirty = true;
    harness.storage_scanner.set_snapshot(ScanSnapshot {
        items: vec![node],
        volume_free_bytes: 9,
        volume_total_bytes: 10,
    });
}

async fn scan_project(harness: &UiHarness, project: &kas_protocol::ProjectId) {
    let id = project.as_str().parse().expect("project id");
    harness.storage.scan_now(id).await.expect("scan");
}

fn cached_item_id(harness: &UiHarness, project: &kas_protocol::ProjectId) -> String {
    let id = project.as_str().parse().expect("project id");
    harness.storage.cached_report(id).expect("cached").items[0]
        .id
        .to_string()
}

async fn recv_until_storage_changed(ws: &mut kas_server::testing::WsStream) -> Event {
    for _ in 0..20 {
        match recv_server_timeout(ws, Duration::from_secs(2)).await {
            Some(ServerMessage::Event {
                event: event @ Event::StorageChanged { .. },
            }) => return event,
            Some(_) => {}
            None => break,
        }
    }
    panic!("expected storage_changed");
}

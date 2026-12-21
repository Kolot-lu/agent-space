//! `/ui` storage report, cleanup and live event.

use super::*;
use kas_app::ScanSnapshot;
use kas_app::testing::scanned;
use kas_domain::{Actor, AgentId, CleanupRequest as DomainCleanup, StorageItemId, StorageItemKind};
use kas_protocol::{CleanupRequest, Event};
use std::time::Duration;

#[tokio::test]
async fn get_storage_returns_cached_report_shape() {
    let (mut ws, _harness, _git, project) = scanned_scratch(128).await;
    let report = storage_report(
        &mut ws,
        RequestId(10),
        Command::GetStorage {
            project_id: project.clone(),
        },
    )
    .await;
    assert_eq!(report.project_id, project);
    assert!(!report.scanning);
    assert_eq!(report.items.len(), 1);
    assert_eq!(report.items[0].rel_path, "scratch");
    assert_eq!(report.items[0].bytes, 128);
    assert_eq!(report.free_bytes, 128);
    assert_eq!(report.disk.free_percent, 90);
    assert_eq!(report.volume_free_bytes, 9);
    assert_eq!(report.volume_total_bytes, 10);
}

#[tokio::test]
async fn rescan_storage_returns_a_fresh_report() {
    let (mut ws, harness, git, project) = scanned_scratch(128).await;
    plant_free_item(&harness, &git.path().to_string_lossy(), 256);
    let report = storage_report(
        &mut ws,
        RequestId(20),
        Command::RescanStorage {
            project_id: project.clone(),
        },
    )
    .await;
    assert_eq!(report.project_id, project);
    assert!(!report.scanning);
    assert_eq!(report.items[0].bytes, 256);
}

#[tokio::test]
async fn dismiss_storage_request_clears_the_flag() {
    let (mut ws, harness, _git, project, item_id) = scanned_keep().await;
    ask_agent_approval(&harness, &project, &item_id).await;
    let report = storage_report(
        &mut ws,
        RequestId(21),
        Command::DismissStorageRequest {
            project_id: project,
            item_id,
        },
    )
    .await;
    assert_eq!(report.items[0].approval_requested_by, None);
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
    let agent = ask_agent_approval(&harness, &project, &item_id).await;
    let report = storage_report(
        &mut ws,
        RequestId(13),
        Command::GetStorage {
            project_id: project,
        },
    )
    .await;
    assert_eq!(
        report.items[0].approval_requested_by,
        Some(kas_protocol::AgentId::new(agent.to_string()))
    );
}

async fn scanned_scratch(
    bytes: u64,
) -> (
    kas_server::testing::WsStream,
    UiHarness,
    tempfile::TempDir,
    kas_protocol::ProjectId,
) {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let project = create_project(&mut ws, "Store", path.clone()).await;
    plant_free_item(&harness, &path, bytes);
    scan_project(&harness, &project).await;
    (ws, harness, git, project)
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

async fn ask_agent_approval(
    harness: &UiHarness,
    project: &kas_protocol::ProjectId,
    item_id: &str,
) -> AgentId {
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
    agent
}

async fn storage_report(
    ws: &mut kas_server::testing::WsStream,
    id: RequestId,
    command: Command,
) -> kas_protocol::StorageReport {
    send_request(ws, id, command).await;
    let Outcome::Success {
        output: CommandOutput::Storage { report },
    } = expect_success(ws, id).await
    else {
        panic!("expected Storage");
    };
    report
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

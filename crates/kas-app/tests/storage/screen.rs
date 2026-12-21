//! Rescan, dismiss request, disk banner and `StorageChanged` on level changes.

use super::fx::{Fx, fx};
use kas_app::testing::scanned;
use kas_app::{AppError, AppEvent, DiskLevel, StorageMarks};
use kas_domain::{Actor, AgentId, CleanupRequest, StorageItemId, StorageItemKind};
use uuid::Uuid;

const GIB: u64 = 1 << 30;

async fn plant_scratch(fx: &Fx, bytes: u64) {
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    let path = zone.join("scratch");
    std::fs::create_dir_all(&path).unwrap();
    fx.plant(vec![scanned(
        StorageItemKind::Other,
        "scratch",
        path,
        bytes,
    )]);
}

fn storage_changed(fx: &Fx) -> usize {
    fx.bus
        .published()
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                AppEvent::StorageChanged { project } if *project == fx.project.id()
            )
        })
        .count()
}

#[tokio::test]
async fn rescan_returns_a_fresh_report() {
    let fx = fx().await;
    plant_scratch(&fx, 10).await;
    fx.scan().await;
    plant_scratch(&fx, 40).await;
    let report = fx.storage.rescan(fx.project.id()).await.unwrap();
    assert!(!report.scanning);
    assert_eq!(report.items[0].bytes, 40);
}

#[tokio::test]
async fn rescan_while_scanning_returns_current_report() {
    let fx = fx().await;
    plant_scratch(&fx, 10).await;
    fx.scan().await;
    fx.scanner.hold_scans();
    fx.storage.schedule_scan(fx.project.id());
    fx.wait_for_scans(2).await;
    assert!(fx.scanner.scan_count() >= 2);
    let before = fx.scanner.scan_count();
    let report = fx.storage.rescan(fx.project.id()).await.unwrap();
    assert!(report.scanning);
    assert_eq!(report.items[0].bytes, 10);
    assert_eq!(fx.scanner.scan_count(), before);
    fx.scanner.release_scans();
}

#[tokio::test]
async fn dismiss_clears_the_flag_and_unknown_id_is_not_found() {
    let fx = fx().await;
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    let path = zone.join("worktrees").join("worker").join("repo");
    std::fs::create_dir_all(&path).unwrap();
    let mut node = scanned(StorageItemKind::Worktree, "worktrees/worker/repo", path, 20);
    node.dirty = true;
    fx.plant(vec![node]);
    fx.scan().await;
    let item = fx.item_id("worktrees/worker/repo").await;
    let agent = AgentId::from_uuid(Uuid::from_u128(7));
    fx.storage
        .cleanup(
            fx.project.id(),
            CleanupRequest::Item(item),
            Actor::Agent(agent),
            false,
        )
        .await
        .unwrap();
    let report = fx
        .storage
        .dismiss_request(fx.project.id(), item)
        .await
        .unwrap();
    assert_eq!(report.items[0].approval_requested_by, None);
    let marks = fx.marks.get_all(fx.project.id()).await.unwrap();
    assert!(
        marks
            .iter()
            .all(|mark| mark.approval_requested_by.is_none())
    );
    let again = fx
        .storage
        .dismiss_request(fx.project.id(), item)
        .await
        .unwrap();
    assert_eq!(again.items[0].approval_requested_by, None);
    let missing = StorageItemId::from_uuid(Uuid::from_u128(99));
    let err = fx
        .storage
        .dismiss_request(fx.project.id(), missing)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound { .. }));
}

#[tokio::test]
async fn scan_keeps_probe_volume_bytes_on_the_report() {
    let fx = fx().await;
    let free = 48 * GIB;
    let total = 460 * GIB;
    fx.scanner.set_snapshot(kas_app::ScanSnapshot {
        items: Vec::new(),
        volume_free_bytes: free,
        volume_total_bytes: total,
    });
    fx.scanner.set_volume_space(free, total);
    let report = fx.storage.scan_now(fx.project.id()).await.unwrap();
    assert_eq!(report.volume_free_bytes, free);
    assert_eq!(report.volume_total_bytes, total);
}

#[tokio::test]
async fn scan_fills_volume_bytes_when_the_probe_snapshot_omits_them() {
    let fx = fx().await;
    let free = 48 * GIB;
    let total = 460 * GIB;
    fx.scanner.set_snapshot(kas_app::ScanSnapshot {
        items: Vec::new(),
        volume_free_bytes: 0,
        volume_total_bytes: 0,
    });
    fx.scanner.set_volume_space(free, total);
    let report = fx.storage.scan_now(fx.project.id()).await.unwrap();
    assert_eq!(report.volume_free_bytes, free);
    assert_eq!(report.volume_total_bytes, total);
}

#[tokio::test]
async fn disk_banner_reflects_warn_and_pause() {
    let fx = fx().await;
    fx.scanner.set_volume_space(30 * GIB, 50 * GIB);
    let (level, percent) = fx.storage.disk_banner(fx.project.id()).await;
    assert_eq!(level, DiskLevel::Ok);
    assert_eq!(percent, 60);

    fx.scanner.set_volume_space(12 * GIB, 50 * GIB);
    fx.storage.check_disk().await;
    assert_eq!(fx.storage.disk_level(fx.project.id()), DiskLevel::Warn);
    assert_eq!(fx.storage.disk_free_percent(fx.project.id()), 24);

    fx.scanner.set_volume_space(4 * GIB, 50 * GIB);
    fx.storage.check_disk().await;
    assert_eq!(fx.storage.disk_level(fx.project.id()), DiskLevel::Pause);
    assert_eq!(fx.storage.disk_free_percent(fx.project.id()), 8);
}

#[tokio::test]
async fn disk_level_change_publishes_storage_changed() {
    let fx = fx().await;
    fx.scanner.set_volume_space(30 * GIB, 50 * GIB);
    fx.storage.check_disk().await;
    let before = storage_changed(&fx);
    fx.scanner.set_volume_space(12 * GIB, 50 * GIB);
    fx.storage.check_disk().await;
    assert!(storage_changed(&fx) > before);
    let after_warn = storage_changed(&fx);
    fx.scanner.set_volume_space(4 * GIB, 50 * GIB);
    fx.storage.check_disk().await;
    assert!(storage_changed(&fx) > after_warn);
    let after_pause = storage_changed(&fx);
    fx.scanner.set_volume_space(30 * GIB, 50 * GIB);
    fx.storage.check_disk().await;
    assert!(storage_changed(&fx) > after_pause);
}

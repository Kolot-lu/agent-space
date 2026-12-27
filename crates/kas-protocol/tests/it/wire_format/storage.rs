//! Wire-format tests: storage commands, report, cleanup and event.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn get_storage_and_cleanup_command_shapes() {
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(11),
            command: Command::GetStorage {
                project_id: ProjectId::new("p1"),
            },
        },
        json!({
            "type": "request",
            "id": 11,
            "command": { "type": "get_storage", "project_id": "p1" }
        }),
    );
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(12),
            command: Command::CleanupStorage {
                project_id: ProjectId::new("p1"),
                request: CleanupRequest::Item {
                    item: "item-1".into(),
                },
                confirmed: false,
            },
        },
        json!({
            "type": "request",
            "id": 12,
            "command": {
                "type": "cleanup_storage",
                "project_id": "p1",
                "request": { "item": "item-1" },
                "confirmed": false
            }
        }),
    );
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(13),
            command: Command::RescanStorage {
                project_id: ProjectId::new("p1"),
            },
        },
        json!({
            "type": "request",
            "id": 13,
            "command": { "type": "rescan_storage", "project_id": "p1" }
        }),
    );
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(14),
            command: Command::DismissStorageRequest {
                project_id: ProjectId::new("p1"),
                item_id: "item-1".into(),
            },
        },
        json!({
            "type": "request",
            "id": 14,
            "command": {
                "type": "dismiss_storage_request",
                "project_id": "p1",
                "item_id": "item-1"
            }
        }),
    );
    assert_wire(&CleanupRequest::All(CleanupAll::AllFree), json!("all_free"));
    assert_wire(
        &CleanupRequest::All(CleanupAll::AllFreeAndAuto),
        json!("all_free_and_auto"),
    );
}

#[test]
fn storage_report_and_cleanup_output_shapes() {
    let report = StorageReport {
        project_id: ProjectId::new("p1"),
        root: "/tmp/demo/.kas".into(),
        total_bytes: 300,
        free_bytes: 100,
        auto_bytes: 50,
        keep_bytes: 150,
        items: vec![StorageItem {
            id: "item-1".into(),
            project_id: ProjectId::new("p1"),
            kind: StorageItemKind::Other,
            rel_path: "scratch".into(),
            bytes: 100,
            class: StorageClass::Free,
            agent: None,
            approval_requested_by: None,
            modified_at: UnixMillis(1_700_000_000_000),
            children: Vec::new(),
        }],
        scanned_at: UnixMillis(1_700_000_000_000),
        volume_free_bytes: 9,
        volume_total_bytes: 10,
        scanning: false,
        disk: StorageDisk {
            level: DiskLevel::Ok,
            free_percent: 90,
            needed_bytes: 0,
        },
        build_output: Some(BuildOutput {
            bytes: 1,
            device_bytes: 2,
            budget_bytes: 3,
            budget_is_default: true,
            last_freed: None,
        }),
        last_auto_cleanup: None,
    };
    assert_wire(
        &CommandOutput::Storage {
            report: report.clone(),
        },
        json!({
            "type": "storage",
            "report": {
                "project_id": "p1",
                "root": "/tmp/demo/.kas",
                "total_bytes": 300,
                "free_bytes": 100,
                "auto_bytes": 50,
                "keep_bytes": 150,
                "items": [{
                    "id": "item-1",
                    "project_id": "p1",
                    "kind": "other",
                    "rel_path": "scratch",
                    "bytes": 100,
                    "class": { "type": "free" },
                    "modified_at": 1_700_000_000_000_i64,
                    "children": []
                }],
                "scanned_at": 1_700_000_000_000_i64,
                "volume_free_bytes": 9,
                "volume_total_bytes": 10,
                "scanning": false,
                "disk": { "level": "ok", "free_percent": 90, "needed_bytes": 0 },
                "build_output": {
                    "bytes": 1,
                    "device_bytes": 2,
                    "budget_bytes": 3,
                    "budget_is_default": true
                }
            }
        }),
    );
    assert_wire(
        &CommandOutput::Cleanup {
            outcome: CleanupOutcome {
                removed: vec!["item-1".into()],
                freed_bytes: 100,
                kept: vec![KeptItem {
                    id: "item-2".into(),
                    reason: KeepReason::Uncommitted,
                }],
                needs_approval: vec!["item-3".into()],
            },
        },
        json!({
            "type": "cleanup",
            "outcome": {
                "removed": ["item-1"],
                "freed_bytes": 100,
                "kept": [{ "id": "item-2", "reason": "uncommitted" }],
                "needs_approval": ["item-3"]
            }
        }),
    );
    let _ = report;
}

#[test]
fn storage_disk_and_auto_cleanup_shapes() {
    assert_wire(
        &StorageDisk {
            level: DiskLevel::Warn,
            free_percent: 8,
            needed_bytes: 5,
        },
        json!({ "level": "warn", "free_percent": 8, "needed_bytes": 5 }),
    );
    assert_wire(
        &StorageDisk {
            level: DiskLevel::Pause,
            free_percent: 4,
            needed_bytes: 6,
        },
        json!({ "level": "pause", "free_percent": 4, "needed_bytes": 6 }),
    );
    assert_wire(
        &AutoCleanup {
            at: UnixMillis(1_700_000_000_000),
            freed_bytes: 42,
        },
        json!({ "at": 1_700_000_000_000_i64, "freed_bytes": 42 }),
    );
}

#[test]
fn storage_item_includes_approval_requested_by() {
    let item = StorageItem {
        id: "item-keep".into(),
        project_id: ProjectId::new("p1"),
        kind: StorageItemKind::Worktree,
        rel_path: "worktrees/worker/repo".into(),
        bytes: 20,
        class: StorageClass::Keep {
            reason: KeepReason::Uncommitted,
        },
        agent: None,
        approval_requested_by: Some(AgentId::new("00000000-0000-0000-0000-000000000007")),
        modified_at: UnixMillis(1_700_000_000_000),
        children: Vec::new(),
    };
    assert_wire(
        &item,
        json!({
            "id": "item-keep",
            "project_id": "p1",
            "kind": "worktree",
            "rel_path": "worktrees/worker/repo",
            "bytes": 20,
            "class": { "type": "keep", "reason": "uncommitted" },
            "approval_requested_by": "00000000-0000-0000-0000-000000000007",
            "modified_at": 1_700_000_000_000_i64,
            "children": []
        }),
    );
}

#[test]
fn storage_changed_event_and_update_project_storage_path() {
    assert_wire(
        &ServerMessage::Event {
            event: Event::StorageChanged {
                project_id: ProjectId::new("p1"),
            },
        },
        json!({
            "type": "event",
            "event": { "type": "storage_changed", "project_id": "p1" }
        }),
    );
    assert_wire(
        &Command::UpdateProject {
            id: ProjectId::new("p1"),
            name: None,
            description: None,
            icon: None,
            storage_path: Some(None),
        },
        json!({
            "type": "update_project",
            "id": "p1",
            "storage_path": null
        }),
    );
    assert_wire(
        &Command::UpdateProject {
            id: ProjectId::new("p1"),
            name: None,
            description: None,
            icon: None,
            storage_path: Some(Some("/tmp/kas-zone".into())),
        },
        json!({
            "type": "update_project",
            "id": "p1",
            "storage_path": "/tmp/kas-zone"
        }),
    );
}

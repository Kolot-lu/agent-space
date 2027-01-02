//! Wire-format tests: daemon update commands, output and event.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

fn sample_status() -> UpdateStatus {
    UpdateStatus {
        current: "1.1.0".into(),
        phase: UpdatePhase::Draining,
        available: Some("1.2.0".into()),
        progress: Some(UpdateProgress {
            done_bytes: 5,
            total_bytes: 10,
        }),
        can_install: true,
        cannot_install_reason: None,
        cannot_install: None,
        waiting_for: vec![AgentId::new("a1")],
        last_check_at: Some(1_798_000_000),
        last_result: Some(UpdateResult {
            from: "1.0.0".into(),
            to: "1.1.0".into(),
            outcome: UpdateOutcome::RolledBack {
                reason: "boot failed".into(),
            },
            at: 1_797_000_000,
            not_resumed: vec![AgentId::new("a2")],
        }),
        settings: UpdateSettings {
            check: true,
            install: InstallMode::WhenIdle,
        },
        error: None,
    }
}

#[test]
fn update_commands_shapes() {
    assert_wire(
        &Command::GetUpdateStatus,
        json!({ "type": "get_update_status" }),
    );
    assert_wire(
        &Command::CheckForUpdate,
        json!({ "type": "check_for_update" }),
    );
    assert_wire(
        &Command::ApplyUpdate {
            version: "1.2.0".into(),
            force: false,
        },
        json!({ "type": "apply_update", "version": "1.2.0", "force": false }),
    );
    assert_wire(&Command::CancelUpdate, json!({ "type": "cancel_update" }));
    assert_wire(
        &Command::SetUpdateSettings {
            settings: UpdateSettings {
                check: false,
                install: InstallMode::Manual,
            },
        },
        json!({
            "type": "set_update_settings",
            "settings": { "check": false, "install": "manual" }
        }),
    );
}

#[test]
fn only_reading_the_status_is_read_only() {
    assert!(Command::GetUpdateStatus.is_read_only());
    assert!(!Command::CheckForUpdate.is_read_only());
    assert!(!Command::CancelUpdate.is_read_only());
    assert!(
        !Command::ApplyUpdate {
            version: "1.2.0".into(),
            force: true
        }
        .is_read_only()
    );
}

#[test]
fn update_status_output_and_event_shapes() {
    let expected_status = json!({
        "current": "1.1.0",
        "phase": "draining",
        "available": "1.2.0",
        "progress": { "done_bytes": 5, "total_bytes": 10 },
        "can_install": true,
        "cannot_install_reason": null,
        "waiting_for": ["a1"],
        "last_check_at": 1_798_000_000,
        "last_result": {
            "from": "1.0.0",
            "to": "1.1.0",
            "outcome": { "type": "rolled_back", "reason": "boot failed" },
            "at": 1_797_000_000,
            "not_resumed": ["a2"]
        },
        "settings": { "check": true, "install": "when_idle" }
    });
    assert_wire(
        &CommandOutput::UpdateStatus {
            status: sample_status(),
        },
        json!({ "type": "update_status", "status": expected_status }),
    );
    assert_wire(
        &ServerMessage::Event {
            event: Event::UpdateStateChanged(sample_status()),
        },
        json!({
            "type": "event",
            "event": {
                "type": "update_state_changed",
                "current": "1.1.0",
                "phase": "draining",
                "available": "1.2.0",
                "progress": { "done_bytes": 5, "total_bytes": 10 },
                "can_install": true,
                "cannot_install_reason": null,
                "waiting_for": ["a1"],
                "last_check_at": 1_798_000_000,
                "last_result": expected_status["last_result"].clone(),
                "settings": { "check": true, "install": "when_idle" }
            }
        }),
    );
}

#[test]
fn update_status_error_is_optional_on_the_wire() {
    let mut status = sample_status();
    status.error = Some("backup failed".into());
    let value = serde_json::to_value(&status).unwrap();
    assert_eq!(value["error"], json!("backup failed"));
    // A daemon that predates the field omits it; the UI still parses the status.
    let mut old = serde_json::to_value(sample_status()).unwrap();
    old.as_object_mut().unwrap().remove("error");
    assert_eq!(
        serde_json::from_value::<UpdateStatus>(old).unwrap().error,
        None
    );
}

#[test]
fn update_outcomes_use_a_type_tag() {
    assert_wire(&UpdateOutcome::Applied, json!({ "type": "applied" }));
    assert_wire(
        &UpdateOutcome::Failed {
            reason: "bad hash".into(),
        },
        json!({ "type": "failed", "reason": "bad hash" }),
    );
}

#[test]
fn a_typed_reason_round_trips_and_an_old_daemon_without_it_still_reads() {
    let mut status = sample_status();
    status.can_install = false;
    status.cannot_install_reason = Some("a development build".into());
    status.cannot_install = Some(CannotInstall::DevBuild);
    let wire = serde_json::to_value(&status).expect("to json");
    assert_eq!(wire["cannot_install"], json!("dev_build"));
    assert_eq!(
        serde_json::from_value::<UpdateStatus>(wire.clone()).expect("read"),
        status
    );
    let mut old = wire;
    old.as_object_mut()
        .expect("object")
        .remove("cannot_install");
    let read: UpdateStatus = serde_json::from_value(old).expect("old daemon");
    assert_eq!(read.cannot_install, None);
    assert_eq!(
        read.cannot_install_reason.as_deref(),
        Some("a development build")
    );
}

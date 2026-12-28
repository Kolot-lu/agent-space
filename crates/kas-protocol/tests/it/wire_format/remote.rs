//! Wire-format tests: remote device frames and commands.

#![allow(clippy::unwrap_used)]

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn device_hello_and_proof_shapes() {
    assert_wire(
        &ClientMessage::DeviceHello {
            protocol_version: 1,
            client_key: "a2V5".into(),
            nonce_c: "bm9uY2U=".into(),
            client: "kas-sidecar".into(),
        },
        json!({
            "type": "device_hello",
            "protocol_version": 1,
            "client_key": "a2V5",
            "nonce_c": "bm9uY2U=",
            "client": "kas-sidecar"
        }),
    );
    assert_wire(
        &ClientMessage::DeviceProof {
            sig_c: "c2ln".into(),
        },
        json!({ "type": "device_proof", "sig_c": "c2ln" }),
    );
}

#[test]
fn pair_request_hides_the_code_in_debug() {
    let message = ClientMessage::PairRequest {
        protocol_version: 1,
        code: SensitiveString::new("ABCDE-FGHJK"),
        client_key: "a2V5".into(),
        client_name: "laptop".into(),
    };
    assert_wire(
        &message,
        json!({
            "type": "pair_request",
            "protocol_version": 1,
            "code": "ABCDE-FGHJK",
            "client_key": "a2V5",
            "client_name": "laptop"
        }),
    );
    assert!(!format!("{message:?}").contains("ABCDE"));
}

#[test]
fn server_device_frames() {
    assert_wire(
        &ServerMessage::DeviceChallenge {
            daemon_key: "a2V5".into(),
            nonce_s: "bm9uY2U=".into(),
            sig_s: "c2ln".into(),
        },
        json!({
            "type": "device_challenge",
            "daemon_key": "a2V5",
            "nonce_s": "bm9uY2U=",
            "sig_s": "c2ln"
        }),
    );
    assert_wire(
        &ServerMessage::PairAccepted {
            daemon_key: "a2V5".into(),
            daemon_name: "vps".into(),
            permission: DevicePermission::ViewOnly,
        },
        json!({
            "type": "pair_accepted",
            "daemon_key": "a2V5",
            "daemon_name": "vps",
            "permission": "view_only"
        }),
    );
    assert_wire(
        &ServerMessage::Welcome {
            protocol_version: 1,
            daemon_version: "0.0.0".into(),
            build_id: None,
            permission: Some(DevicePermission::Full),
            started_by: None,
            started_at_ms: None,
        },
        json!({
            "type": "welcome",
            "protocol_version": 1,
            "daemon_version": "0.0.0",
            "permission": "full"
        }),
    );
}

#[test]
fn error_codes_and_commands() {
    assert_eq!(
        serde_json::to_value(ErrorCode::Forbidden).unwrap(),
        json!("forbidden")
    );
    assert_eq!(
        serde_json::to_value(ErrorCode::RateLimited).unwrap(),
        json!("rate_limited")
    );
    assert_wire(
        &Command::CreatePairingCode {
            permission: DevicePermission::Full,
            name: None,
        },
        json!({ "type": "create_pairing_code", "permission": "full" }),
    );
    assert_wire(
        &Command::ListPairedClients,
        json!({ "type": "list_paired_clients" }),
    );
}

#[test]
fn read_only_classification_is_consistent() {
    assert!(Command::ListProjects.is_read_only());
    assert!(!Command::ListPairedClients.is_read_only());
    let shutdown = Command::Shutdown { force: false };
    assert!(!shutdown.is_read_only());
    assert_eq!(shutdown.name(), "Shutdown");
    let names: std::collections::HashSet<&str> = Command::CLASSES.iter().map(|c| c.0).collect();
    assert_eq!(names.len(), Command::CLASSES.len(), "variant listed twice");
}

#[test]
fn folder_commands_and_outputs() {
    assert_wire(
        &Command::BrowseDirs { path: None },
        json!({ "type": "browse_dirs" }),
    );
    assert_wire(
        &Command::BrowseDirs {
            path: Some("/srv/work".into()),
        },
        json!({ "type": "browse_dirs", "path": "/srv/work" }),
    );
    assert_wire(
        &Command::CloneRepo {
            url: "https://example.com/a.git".into(),
            into: "/srv/work/a".into(),
        },
        json!({ "type": "clone_repo", "url": "https://example.com/a.git", "into": "/srv/work/a" }),
    );
    assert_wire(
        &Command::CreateDir {
            parent: "/srv/work".into(),
            name: "app".into(),
        },
        json!({ "type": "create_dir", "parent": "/srv/work", "name": "app" }),
    );
    assert!(
        !Command::CreateDir {
            parent: String::new(),
            name: String::new()
        }
        .is_read_only()
    );
    assert!(Command::BrowseDirs { path: None }.is_read_only());
    assert!(
        !Command::CloneRepo {
            url: String::new(),
            into: String::new()
        }
        .is_read_only()
    );
    assert_wire(
        &CommandOutput::DirListing {
            path: "/srv".into(),
            parent: None,
            entries: vec![DirEntryDto {
                name: "a".into(),
                path: "/srv/a".into(),
                is_git: true,
            }],
        },
        json!({ "type": "dir_listing", "path": "/srv",
                "entries": [{ "name": "a", "path": "/srv/a", "is_git": true }] }),
    );
    assert_wire(
        &CommandOutput::ClonedRepo {
            path: "/srv/a".into(),
        },
        json!({ "type": "cloned_repo", "path": "/srv/a" }),
    );
}

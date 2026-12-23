//! The maintenance session wire is frozen: these byte strings must never change.

use kas_protocol::*;

fn bytes<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap()
}

#[test]
fn requests_are_pinned() {
    assert_eq!(
        bytes(&MaintenanceRequest::Status),
        r#"{"maintenance":"status"}"#
    );
    assert_eq!(
        bytes(&MaintenanceRequest::Check),
        r#"{"maintenance":"check"}"#
    );
    assert_eq!(
        bytes(&MaintenanceRequest::Apply {
            version: "1.2.0".into()
        }),
        r#"{"maintenance":"apply","version":"1.2.0"}"#
    );
}

#[test]
fn requests_parse_from_the_pinned_bytes() {
    let apply: MaintenanceRequest =
        serde_json::from_str(r#"{"maintenance":"apply","version":"1.2.0"}"#).unwrap();
    assert_eq!(
        apply,
        MaintenanceRequest::Apply {
            version: "1.2.0".into()
        }
    );
    assert!(serde_json::from_str::<MaintenanceRequest>(r#"{"maintenance":"other"}"#).is_err());
    assert!(serde_json::from_str::<MaintenanceRequest>(r#"{"type":"list_projects"}"#).is_err());
}

#[test]
fn the_reply_is_pinned() {
    let reply = MaintenanceReply {
        maintenance_status: MaintenanceStatus {
            daemon_version: "1.1.0".into(),
            phase: UpdatePhase::Ready,
            available: Some("1.2.0".into()),
            can_install: true,
            reason: None,
        },
    };
    assert_eq!(
        bytes(&reply),
        r#"{"maintenance_status":{"daemon_version":"1.1.0","phase":"ready","available":"1.2.0","can_install":true,"reason":null}}"#
    );
    assert_eq!(
        serde_json::from_str::<MaintenanceReply>(&bytes(&reply)).unwrap(),
        reply
    );
}

#[test]
fn the_hello_is_pinned() {
    let hello = MaintenanceHello {
        maintenance_hello: MaintenanceDaemon {
            server_protocol: 2,
            daemon_version: "1.1.0".into(),
            build_id: "abc+1:2".into(),
        },
    };
    assert_eq!(
        bytes(&hello),
        r#"{"maintenance_hello":{"server_protocol":2,"daemon_version":"1.1.0","build_id":"abc+1:2"}}"#
    );
}

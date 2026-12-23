//! Wire-format tests: sidecar `/control` frames and device types.

#![allow(clippy::unwrap_used)]

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn transports_use_a_kind_tag_and_default_the_remote_port() {
    assert_wire(
        &Transport::Ssh {
            target: "user@example.invalid".into(),
            port: Some(2222),
            identity_file: None,
            remote_port: 7420,
        },
        json!({"kind": "ssh", "target": "user@example.invalid", "port": 2222, "remote_port": 7420}),
    );
    let bare: Transport =
        serde_json::from_value(json!({"kind": "ssh", "target": "user@example.invalid"})).unwrap();
    assert_eq!(
        bare,
        Transport::Ssh {
            target: "user@example.invalid".into(),
            port: None,
            identity_file: None,
            remote_port: DEFAULT_REMOTE_PORT,
        }
    );
    assert_wire(
        &Transport::Direct {
            url: "ws://10.0.0.2:7420".into(),
        },
        json!({"kind": "direct", "url": "ws://10.0.0.2:7420"}),
    );
}

#[test]
fn device_status_shapes() {
    assert_wire(&DeviceStatus::Connecting, json!({"state": "connecting"}));
    assert_wire(
        &DeviceStatus::Online {
            path: ConnectPath::IrohRelayed,
            rtt_ms: 42,
        },
        json!({"state": "online", "path": "iroh_relayed", "rtt_ms": 42}),
    );
    assert_wire(
        &DeviceStatus::Offline {
            since: UnixMillis(5),
            error: "refused".into(),
        },
        json!({"state": "offline", "since": 5, "error": "refused"}),
    );
    assert_wire(
        &DeviceStatus::Incompatible {
            daemon_version: Some("9.0.0".into()),
        },
        json!({"state": "incompatible", "daemon_version": "9.0.0"}),
    );
    assert_wire(
        &DeviceStatus::Unauthorized,
        json!({"state": "unauthorized"}),
    );
}

#[test]
fn control_requests_and_events() {
    assert_wire(
        &ControlClientMessage::Request {
            id: RequestId(3),
            request: ControlRequest::RemoveDevice {
                device: "abc".into(),
                revoke_remote: true,
            },
        },
        json!({"type": "request", "id": 3, "request": {
            "type": "remove_device", "device": "abc", "revoke_remote": true}}),
    );
    assert_wire(
        &ControlServerMessage::Event {
            event: ControlEvent::DeviceStatusChanged {
                device: "abc".into(),
                status: DeviceStatus::Unauthorized,
            },
        },
        json!({"type": "event", "event": {
            "type": "device_status_changed", "device": "abc",
            "status": {"state": "unauthorized"}}}),
    );
}

#[test]
fn add_device_hides_the_pair_code_in_debug() {
    let request = ControlRequest::AddDevice {
        name: "vps".into(),
        transport: Transport::Direct {
            url: "ws://10.0.0.2:7420".into(),
        },
        pair_code: SensitiveString::new("ABCDE-FGHJK"),
    };
    assert!(!format!("{request:?}").contains("ABCDE"));
    let value = serde_json::to_value(&request).unwrap();
    assert_eq!(value["pair_code"], "ABCDE-FGHJK");
}

#[test]
fn forward_requests_outputs_and_events() {
    assert_wire(
        &ControlRequest::OpenForward {
            device: "abc".into(),
            port: 5173,
            local_port: None,
        },
        json!({"type": "open_forward", "device": "abc", "port": 5173}),
    );
    assert_wire(
        &ControlRequest::OpenForward {
            device: "abc".into(),
            port: 5173,
            local_port: Some(5174),
        },
        json!({"type": "open_forward", "device": "abc", "port": 5173, "local_port": 5174}),
    );
    assert_wire(
        &ControlRequest::CloseForward {
            device: "abc".into(),
            local_port: 5173,
        },
        json!({"type": "close_forward", "device": "abc", "local_port": 5173}),
    );
    assert_wire(
        &ControlRequest::ListForwards { device: None },
        json!({"type": "list_forwards"}),
    );
    let record = ForwardRecord {
        device: "abc".into(),
        remote_port: 5173,
        local_port: 5174,
        state: ForwardState::Open,
        error: None,
    };
    assert_wire(
        &ControlOutput::Forward {
            forward: record.clone(),
        },
        json!({"type": "forward", "forward": {
            "device": "abc", "remote_port": 5173, "local_port": 5174, "state": "open"}}),
    );
    assert_wire(
        &ControlOutput::Forwards {
            forwards: vec![ForwardRecord {
                state: ForwardState::Closed,
                error: Some("device went offline".into()),
                ..record
            }],
        },
        json!({"type": "forwards", "forwards": [{
            "device": "abc", "remote_port": 5173, "local_port": 5174, "state": "closed",
            "error": "device went offline"}]}),
    );
    assert_wire(
        &ControlEvent::ForwardsChanged {
            device: "abc".into(),
        },
        json!({"type": "forwards_changed", "device": "abc"}),
    );
}

#[test]
fn forward_header_and_status_bytes() {
    assert_wire(
        &ForwardHeader {
            port: 5173,
            open: false,
        },
        json!({"port": 5173}),
    );
    assert_wire(
        &ForwardHeader {
            port: 5173,
            open: true,
        },
        json!({"port": 5173, "open": true}),
    );
    let statuses = [
        (ForwardStatus::Ok, 0),
        (ForwardStatus::Refused, 1),
        (ForwardStatus::NotListed, 2),
        (ForwardStatus::DialFailed, 3),
    ];
    for (status, byte) in statuses {
        assert_eq!(status.byte(), byte);
        assert_eq!(ForwardStatus::from_byte(byte), status);
    }
    assert_eq!(ForwardStatus::from_byte(200), ForwardStatus::Refused);
}

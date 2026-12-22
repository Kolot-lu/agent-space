//! Wire-format tests: Preview commands, output and event.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

fn server() -> PreviewServerDto {
    PreviewServerDto {
        agent: AgentId::new("a1"),
        port: 5173,
        bind: BindScopeDto::Loopback,
        kind: ServerKindDto::Frontend,
        label: "frontend dev server".into(),
        command: "node vite --port".into(),
        pid: 42,
        state: ServerStateDto::Up,
        shared: false,
        since: UnixMillis(1000),
        last_seen: UnixMillis(2000),
    }
}

fn server_json() -> serde_json::Value {
    json!({
        "agent": "a1", "port": 5173, "bind": "loopback", "kind": "frontend",
        "label": "frontend dev server", "command": "node vite --port", "pid": 42,
        "state": "up", "shared": false, "since": 1000, "last_seen": 2000
    })
}

#[test]
fn preview_commands_and_output_shapes() {
    assert_wire(
        &Command::ListPreviewServers {
            agent: AgentId::new("a1"),
        },
        json!({ "type": "list_preview_servers", "agent": "a1" }),
    );
    assert_wire(
        &Command::WatchPreview {
            agent: AgentId::new("a1"),
            on: true,
        },
        json!({ "type": "watch_preview", "agent": "a1", "on": true }),
    );
    assert_wire(
        &CommandOutput::PreviewServers {
            servers: vec![server()],
        },
        json!({ "type": "preview_servers", "servers": [server_json()] }),
    );
}

#[test]
fn preview_servers_changed_event_shape() {
    assert_wire(
        &ServerMessage::Event {
            event: Event::PreviewServersChanged {
                agent: AgentId::new("a1"),
                servers: vec![server()],
            },
        },
        json!({
            "type": "event",
            "event": { "type": "preview_servers_changed", "agent": "a1", "servers": [server_json()] }
        }),
    );
}

#[test]
fn both_read_commands_are_read_only() {
    assert!(
        Command::ListPreviewServers {
            agent: AgentId::new("a1")
        }
        .is_read_only()
    );
    assert!(
        Command::WatchPreview {
            agent: AgentId::new("a1"),
            on: false
        }
        .is_read_only()
    );
}

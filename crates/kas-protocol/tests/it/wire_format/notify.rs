//! Wire-format tests: notification commands, output and event.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn notify_commands_and_output_shapes() {
    assert_wire(
        &Command::GetNotifySettings,
        json!({ "type": "get_notify_settings" }),
    );
    assert_wire(
        &Command::SetNotifyEvent {
            kind: NoticeKindDto::BudgetExceeded,
            enabled: false,
        },
        json!({ "type": "set_notify_event", "kind": "budget_exceeded", "enabled": false }),
    );
    assert_wire(
        &CommandOutput::NotifySettings {
            events: vec![NotifyEventDto {
                kind: NoticeKindDto::NeedsInput,
                enabled: true,
            }],
        },
        json!({
            "type": "notify_settings",
            "events": [{ "kind": "needs_input", "enabled": true }]
        }),
    );
}

#[test]
fn notice_raised_event_shape() {
    assert_wire(
        &ServerMessage::Event {
            event: Event::NoticeRaised(NoticeDto {
                id: "n1".into(),
                kind: NoticeKindDto::TaskFailed,
                project: ProjectId::new("p1"),
                agent: Some(AgentId::new("a1")),
                task: None,
                question: None,
                title: "Login failed".into(),
                body: "In Shop".into(),
            }),
        },
        json!({
            "type": "event",
            "event": {
                "type": "notice_raised",
                "id": "n1",
                "kind": "task_failed",
                "project": "p1",
                "agent": "a1",
                "title": "Login failed",
                "body": "In Shop"
            }
        }),
    );
}

#[test]
fn only_the_read_command_is_read_only() {
    assert!(Command::GetNotifySettings.is_read_only());
    assert!(
        !Command::SetNotifyEvent {
            kind: NoticeKindDto::TaskDone,
            enabled: true
        }
        .is_read_only()
    );
}

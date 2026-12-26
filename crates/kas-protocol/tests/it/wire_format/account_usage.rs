//! Wire-format tests: account usage.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn list_account_usage_command_and_output_shapes() {
    let list = ClientMessage::Request {
        id: RequestId(11),
        command: Command::ListAccountUsage,
    };
    assert_wire(
        &list,
        json!({
            "type": "request",
            "id": 11,
            "command": { "type": "list_account_usage" }
        }),
    );
    let msg = ServerMessage::Response {
        id: RequestId(12),
        outcome: Outcome::Success {
            output: CommandOutput::AccountUsage {
                usage: vec![AccountUsageDto {
                    provider: "claude".into(),
                    source: UsageSource::AcpQuota,
                    observed_at: UnixMillis(1_700_000_000_000),
                    pools: vec![UsagePoolDto {
                        id: "plan".into(),
                        label: "Plan usage".into(),
                        state: UsagePoolState::Available,
                        description: None,
                        scope: None,
                        meters: vec![UsageMeterDto {
                            id: "seven_day".into(),
                            label: "Weekly limit".into(),
                            kind: UsageMeterKind::Weekly,
                            window: Some("P7D".into()),
                            used_percent: Some(16.0),
                            resets_at: Some(UnixMillis(1_700_000_100_000)),
                            status: UsageMeterStatus::Warning,
                        }],
                    }],
                }],
            },
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "response",
            "id": 12,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "account_usage",
                    "usage": [{
                        "provider": "claude",
                        "source": "acp_quota",
                        "observed_at": 1_700_000_000_000_i64,
                        "pools": [{
                            "id": "plan",
                            "label": "Plan usage",
                            "state": "available",
                            "meters": [{
                                "id": "seven_day",
                                "label": "Weekly limit",
                                "kind": "weekly",
                                "window": "P7D",
                                "used_percent": 16.0,
                                "resets_at": 1_700_000_100_000_i64,
                                "status": "warning"
                            }]
                        }]
                    }]
                }
            }
        }),
    );
}

#[test]
fn account_usage_changed_event_shape() {
    let msg = ServerMessage::Event {
        event: Event::AccountUsageChanged {
            provider: "claude".into(),
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "event",
            "event": { "type": "account_usage_changed", "provider": "claude" }
        }),
    );
}

#[test]
fn refresh_account_usage_command_shape() {
    assert_wire(
        &ClientMessage::Request {
            id: RequestId(13),
            command: Command::RefreshAccountUsage,
        },
        json!({
            "type": "request",
            "id": 13,
            "command": { "type": "refresh_account_usage" }
        }),
    );
}

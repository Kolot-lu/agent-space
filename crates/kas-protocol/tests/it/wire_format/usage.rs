//! Wire-format tests: usage commands, outputs and events. Tokens only.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn get_usage_summary_command_and_output_shapes() {
    let msg = ClientMessage::Request {
        id: RequestId(11),
        command: Command::GetUsageSummary {
            project: Some(ProjectId::new("p1")),
            window: UsageWindowDto::Today,
            group: UsageGroupDto::Role,
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "request",
            "id": 11,
            "command": {
                "type": "get_usage_summary",
                "project": "p1",
                "window": "today",
                "group": "role"
            }
        }),
    );
    let all = ClientMessage::Request {
        id: RequestId(12),
        command: Command::GetUsageSummary {
            project: None,
            window: UsageWindowDto::All,
            group: UsageGroupDto::Project,
        },
    };
    let encoded = serde_json::to_value(&all).unwrap();
    assert!(encoded.pointer("/command/project").is_none());
}

#[test]
fn budget_commands_round_trip_without_cost_fields() {
    let save = ClientMessage::Request {
        id: RequestId(13),
        command: Command::SaveBudget {
            input: BudgetInputDto {
                id: None,
                scope: BudgetScopeDto::Role {
                    project: ProjectId::new("p1"),
                    role: "core".into(),
                },
                period: BudgetPeriodDto::Day,
                max_tokens: 100,
            },
        },
    };
    let encoded = serde_json::to_string(&save).unwrap();
    assert!(!encoded.contains("cost"));
    assert!(!encoded.contains('$'));
    let back: ClientMessage = serde_json::from_str(&encoded).unwrap();
    assert_eq!(back, save);

    let output = ServerMessage::Response {
        id: RequestId(14),
        outcome: Outcome::Success {
            output: CommandOutput::UsageSummary {
                summary: UsageSummaryDto {
                    today: 50,
                    this_week: 50,
                    rows: vec![UsageRowDto {
                        key: "core".into(),
                        label: "core".into(),
                        tokens: TokenUsage {
                            input: 40,
                            output: 10,
                            cache_read: 0,
                            cache_write: 0,
                        },
                        share_percent: 100.0,
                    }],
                    daily: vec![DailyTokensDto {
                        day: "1970-01-01".into(),
                        total: 50,
                    }],
                    output_raw_bytes: 0,
                    output_delivered_bytes: 0,
                },
            },
        },
    };
    let encoded = serde_json::to_string(&output).unwrap();
    assert!(!encoded.to_ascii_lowercase().contains("cost"));
    assert!(!encoded.contains('$'));
}

#[test]
fn usage_events_shape() {
    let changed = ServerMessage::Event {
        event: Event::UsageChanged {
            project: ProjectId::new("p1"),
        },
    };
    assert_wire(
        &changed,
        json!({
            "type": "event",
            "event": { "type": "usage_changed", "project": "p1" }
        }),
    );
    let budget = ServerMessage::Event {
        event: Event::UsageBudget {
            project: ProjectId::new("p1"),
            status: BudgetStatusDto {
                budget: TokenBudgetDto {
                    id: BudgetId::new("00000000-0000-0000-0000-00000000000b"),
                    scope: BudgetScopeDto::Project {
                        project: ProjectId::new("p1"),
                    },
                    period: BudgetPeriodDto::Total,
                    max_tokens: 40,
                },
                used: 50,
                percent: 125.0,
                level: BudgetLevelDto::Exceeded,
                period_start: UnixMillis(0),
            },
        },
    };
    let encoded = serde_json::to_string(&budget).unwrap();
    assert!(encoded.contains("\"type\":\"usage_budget\""));
    assert!(!encoded.contains("cost"));
    assert!(!encoded.contains('$'));
}

//! Wire-format tests: model stats command and output. Tokens only.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn get_model_stats_command_and_output_shapes() {
    let msg = ClientMessage::Request {
        id: RequestId(21),
        command: Command::GetModelStats {
            project: Some(ProjectId::new("p1")),
            window: StatsWindowDto::Last30Days,
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "request",
            "id": 21,
            "command": {
                "type": "get_model_stats",
                "project": "p1",
                "window": "last30_days"
            }
        }),
    );
    let output = ServerMessage::Response {
        id: RequestId(22),
        outcome: Outcome::Success {
            output: CommandOutput::ModelStats {
                stats: ModelStatsDto {
                    rows: vec![ModelStatsRowDto {
                        provider: "claude".into(),
                        model: "opus".into(),
                        role: "core".into(),
                        tasks: 2,
                        first_pass_percent: 50.0,
                        rework_avg: 0.5,
                        active_avg: SizeDurationsDto {
                            s: Some(1000),
                            m: None,
                            l: None,
                        },
                        active_estimated: true,
                        tokens_per_task: 30,
                    }],
                    hints: Vec::new(),
                    unattributed: 1,
                },
            },
        },
    };
    let encoded = serde_json::to_string(&output).unwrap();
    assert!(!encoded.to_ascii_lowercase().contains("cost"));
    assert!(!encoded.contains('$'));
    let back: ServerMessage = serde_json::from_str(&encoded).unwrap();
    assert_eq!(back, output);
}

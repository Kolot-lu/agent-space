//! `/ui` model stats command on fakes.

use super::*;
use kas_protocol::{Command, CommandOutput, Outcome, RequestId, StatsWindowDto};

#[tokio::test]
async fn model_stats_round_trip_without_cost_fields() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("stats-round").await;
    let _ = git;
    send_request(
        &mut ws,
        RequestId(601),
        Command::GetModelStats {
            project: Some(agent.project_id.clone()),
            window: StatsWindowDto::All,
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(601)).await {
        Outcome::Success {
            output: CommandOutput::ModelStats { stats },
        } => {
            let encoded = serde_json::to_string(&stats).expect("json");
            assert!(!encoded.to_ascii_lowercase().contains("cost"));
            assert!(!encoded.contains('$'));
        }
        other => panic!("expected ModelStats, got {other:?}"),
    }
}

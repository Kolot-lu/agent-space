//! `/ui` autonomy get/set/pause/resume round trips and `AutonomyChanged`.

use super::*;
use kas_protocol::{
    AutonomyMode, AutonomyPolicy, AutonomyState, Budget, Command, CommandOutput, Event, Outcome,
    RequestId,
};

#[tokio::test]
async fn autonomy_commands_round_trip_and_publish_changed() {
    let (mut ws, _harness, _git, agent) = connect_with_idle_agent("secret").await;
    let project = agent.project_id.clone();

    send_request(
        &mut ws,
        RequestId(80),
        Command::GetAutonomy {
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output:
            CommandOutput::Autonomy {
                policy,
                state,
                tokens_used,
                minutes_used,
            },
    } = expect_success(&mut ws, RequestId(80)).await
    else {
        panic!("expected Autonomy");
    };
    assert_eq!(policy.mode, AutonomyMode::Manual);
    assert_eq!(policy.max_consecutive_failures, 3);
    assert!(matches!(state, AutonomyState::Running { .. }));
    assert_eq!(tokens_used, 0);
    assert_eq!(minutes_used, 0);

    send_request(
        &mut ws,
        RequestId(81),
        Command::SetAutonomyPolicy {
            project: project.clone(),
            policy: AutonomyPolicy {
                mode: AutonomyMode::Semi,
                max_consecutive_failures: 4,
                budget: Budget {
                    max_tokens: Some(50),
                    max_minutes: Some(10),
                },
            },
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(81)).await
    else {
        panic!("expected Done");
    };
    wait_autonomy_changed(&mut ws, &project).await;

    send_request(
        &mut ws,
        RequestId(82),
        Command::PauseAutonomy {
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(82)).await
    else {
        panic!("expected Done");
    };

    send_request(
        &mut ws,
        RequestId(83),
        Command::GetAutonomy {
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Autonomy { policy, state, .. },
    } = expect_success(&mut ws, RequestId(83)).await
    else {
        panic!("expected Autonomy");
    };
    assert_eq!(policy.mode, AutonomyMode::Semi);
    assert!(matches!(
        state,
        AutonomyState::Stopped {
            reason: kas_protocol::AutonomyStopReason::UserPaused,
            ..
        }
    ));

    send_request(&mut ws, RequestId(84), Command::ResumeAutonomy { project }).await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(&mut ws, RequestId(84)).await
    else {
        panic!("expected Done");
    };
}

async fn wait_autonomy_changed(
    ws: &mut kas_server::testing::WsStream,
    project: &kas_protocol::ProjectId,
) {
    loop {
        match recv_server(ws).await {
            kas_protocol::ServerMessage::Event {
                event: Event::AutonomyChanged { project: seen },
            } if seen == *project => return,
            kas_protocol::ServerMessage::Event { .. } => {}
            other => panic!("expected AutonomyChanged, got {other:?}"),
        }
    }
}

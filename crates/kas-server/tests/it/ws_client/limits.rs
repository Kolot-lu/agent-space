//! `/ui` `ListLimits` / `ResumeAgentNow` round-trips.

use super::*;
use kas_app::testing::force_waiting_limit;
use kas_domain::LimitKind;
use kas_protocol::AgentId;

#[tokio::test]
async fn list_limits_returns_active_timer() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent("secret").await;
    let id = parse_domain_agent_id(&agent.id);
    let resets_at = Some(time::OffsetDateTime::UNIX_EPOCH);
    force_waiting_limit(harness.deps.agents.as_ref(), id, resets_at)
        .await
        .expect("waiting");
    harness
        .limits
        .on_limit_hit(id, LimitKind::Weekly, resets_at)
        .await
        .expect("on_limit_hit");

    send_request(&mut ws, RequestId(1), Command::ListLimits).await;
    let Outcome::Success {
        output: CommandOutput::Limits { limits },
    } = expect_success(&mut ws, RequestId(1)).await
    else {
        panic!("expected Limits");
    };
    assert_eq!(limits.len(), 1);
    assert_eq!(limits[0].provider, "claude");
    assert_eq!(limits[0].kind, "weekly");
    assert_eq!(limits[0].agents, vec![AgentId::new(id.to_string())]);
    assert!(limits[0].resets_at.is_some());
}

#[tokio::test]
async fn resume_agent_now_on_waiting_runs() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent("secret").await;
    let id = parse_domain_agent_id(&agent.id);
    force_waiting_limit(harness.deps.agents.as_ref(), id, None)
        .await
        .expect("waiting");
    harness
        .limits
        .on_limit_hit(id, LimitKind::Unknown, None)
        .await
        .expect("on_limit_hit");

    send_request(
        &mut ws,
        RequestId(2),
        Command::ResumeAgentNow {
            agent: agent.id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Agent { agent: resumed },
    } = expect_success(&mut ws, RequestId(2)).await
    else {
        panic!("expected Agent");
    };
    assert!(
        matches!(
            resumed.status,
            AgentStatus::Running | AgentStatus::Idle | AgentStatus::Failed { .. }
        ),
        "unexpected status {:?}",
        resumed.status
    );
}

#[tokio::test]
async fn resume_agent_now_on_idle_errors() {
    let (mut ws, _harness, _git, agent) = connect_with_idle_agent("secret").await;
    send_request(
        &mut ws,
        RequestId(3),
        Command::ResumeAgentNow {
            agent: agent.id.clone(),
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(3)).await {
        Outcome::Failure { error } => {
            assert!(
                !error.message.is_empty(),
                "expected a domain/invalid error message"
            );
        }
        Outcome::Success { output } => panic!("expected Failure, got {output:?}"),
    }
}

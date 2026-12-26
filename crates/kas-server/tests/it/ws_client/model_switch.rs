use super::*;
use kas_protocol::ErrorCode;
use kas_server::testing::request_outcome;

#[tokio::test]
async fn set_agent_model_switches_the_live_session_and_returns_the_agent() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent("secret").await;
    harness
        .connector
        .allow_model("claude", "sonnet", &["low", "high"], true)
        .expect("sonnet");
    let outcome = request_outcome(
        &mut ws,
        80,
        Command::SetAgentModel {
            agent: agent.id.clone(),
            model: "sonnet".into(),
            reasoning_effort: Some("high".into()),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Agent { agent: updated },
    } = outcome
    else {
        panic!("expected Agent, got {outcome:?}");
    };
    assert_eq!(updated.model.model, "sonnet");
    assert_eq!(updated.model.reasoning_effort.as_deref(), Some("high"));
    let session = harness
        .connector
        .session(parse_domain_agent_id(&agent.id))
        .expect("session");
    let switched = session.record().models;
    assert_eq!(switched.len(), 1);
    assert_eq!(switched[0].model.as_str(), "sonnet");
}

#[tokio::test]
async fn set_agent_model_rejects_a_model_the_catalog_does_not_list() {
    let (mut ws, harness, _git, agent) = connect_with_idle_agent("secret").await;
    harness
        .connector
        .allow_model("claude", "sonnet", &[], true)
        .expect("sonnet");
    let outcome = request_outcome(
        &mut ws,
        81,
        Command::SetAgentModel {
            agent: agent.id.clone(),
            model: "no-such-model".into(),
            reasoning_effort: None,
        },
    )
    .await;
    let Outcome::Failure { error } = outcome else {
        panic!("expected a failure, got {outcome:?}");
    };
    assert_eq!(error.code, ErrorCode::BadRequest, "{}", error.message);
}

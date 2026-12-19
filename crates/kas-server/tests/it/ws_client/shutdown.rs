use super::*;
use kas_domain::{AgentCommand, AgentId as DomainAgentId};

#[tokio::test]
async fn shutdown_stops_server_and_frees_port() {
    let harness = serve("secret").await;
    let addr = harness.addr;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;

    send_request(&mut ws, RequestId(1), Command::Shutdown).await;
    match expect_success(&mut ws, RequestId(1)).await {
        Outcome::Success {
            output: CommandOutput::Done,
        } => {}
        other => panic!("expected Done, got {other:?}"),
    }

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        if tokio::net::TcpListener::bind(addr).await.is_ok() {
            break;
        }
        assert!(
            tokio::time::Instant::now() <= deadline,
            "port {addr} still in use after shutdown"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn shutdown_refuses_when_agent_is_busy() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;

    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    mark_agent_running(&harness, &agent.id).await;

    send_request(&mut ws, RequestId(40), Command::Shutdown).await;
    match expect_success(&mut ws, RequestId(40)).await {
        Outcome::Failure { error } => {
            assert_eq!(error.code, ErrorCode::Busy);
        }
        Outcome::Success { output } => panic!("expected Busy, got success {output:?}"),
    }
    assert!(
        !harness.shutdown.is_requested(),
        "busy shutdown must not signal stop"
    );
}

async fn mark_agent_running(harness: &UiHarness, agent_id: &kas_protocol::AgentId) {
    let id: DomainAgentId = agent_id.as_str().parse().expect("agent id");
    let mut agent = harness
        .deps
        .agents
        .get(id)
        .await
        .expect("load agent")
        .expect("agent exists");
    agent
        .apply(AgentCommand::TurnStarted)
        .expect("idle -> running");
    harness.deps.agents.save(&agent).await.expect("save agent");
}

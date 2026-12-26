use super::*;
use kas_domain::{AgentCommand, AgentId as DomainAgentId};
use kas_protocol::PendingWork;
use kas_server::testing::WsStream;

#[tokio::test]
async fn shutdown_stops_server_and_frees_port() {
    let harness = serve("secret").await;
    let addr = harness.addr;
    let mut ws = app_session(&harness).await;
    expect_done(&mut ws, RequestId(1), Command::Shutdown { force: false }).await;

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
    let (mut ws, _git, _agent) = with_busy_agent(&harness).await;

    send_request(&mut ws, RequestId(40), Command::Shutdown { force: false }).await;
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

#[tokio::test]
async fn forced_shutdown_stops_busy_agents_first() {
    let harness = serve("secret").await;
    let (mut ws, _git, agent) = with_busy_agent(&harness).await;

    expect_done(&mut ws, RequestId(41), Command::Shutdown { force: true }).await;
    assert!(harness.shutdown.is_requested());
    let stored = stored_agent(&harness, &agent.id).await;
    assert!(
        !kas_app::is_busy_status(stored.status()),
        "the agent was stopped, got {:?}",
        stored.status()
    );
}

#[tokio::test]
async fn running_commands_are_pending_work_and_block_a_plain_shutdown() {
    let harness = serve("secret").await;
    let mut ws = app_session(&harness).await;
    assert_eq!(
        pending_work(&mut ws, RequestId(50)).await,
        PendingWork::default()
    );

    let git = make_git_dir();
    let project = super::commands::create_command_project(&mut ws, git.path()).await;
    let domain: kas_domain::ProjectId = project.as_str().parse().expect("project");
    let _runs = super::commands::seed_heavy_pair(&harness, domain).await;
    let work = pending_work(&mut ws, RequestId(51)).await;
    assert_eq!(work.commands, 2, "one running and one queued: {work:?}");
    assert_eq!(work.working_agents, 0);

    send_request(&mut ws, RequestId(52), Command::Shutdown { force: false }).await;
    match expect_success(&mut ws, RequestId(52)).await {
        Outcome::Failure { error } => assert_eq!(error.code, ErrorCode::Busy),
        Outcome::Success { output } => panic!("expected Busy, got {output:?}"),
    }
    assert!(!harness.shutdown.is_requested());
}

#[tokio::test]
async fn forced_shutdown_drains_so_nothing_new_starts() {
    let harness = serve("secret").await;
    let (mut ws, _git, agent) = with_busy_agent(&harness).await;
    assert_eq!(pending_work(&mut ws, RequestId(60)).await.working_agents, 1);

    expect_done(&mut ws, RequestId(61), Command::Shutdown { force: true }).await;
    assert!(harness.agents.is_draining(), "new starts are refused");
    let resume = Command::ResumeAgent {
        agent: agent.id.clone(),
    };
    send_request(&mut ws, RequestId(62), resume).await;
    match expect_success(&mut ws, RequestId(62)).await {
        // The drain's refusal (`AppError::Busy` on the wire).
        Outcome::Failure { error } => {
            assert_eq!(error.code, ErrorCode::InvalidTransition);
            assert!(error.message.contains("in progress"), "{}", error.message);
        }
        Outcome::Success { output } => panic!("expected the drain refusal, got {output:?}"),
    }
}

#[tokio::test]
async fn forced_shutdown_during_an_update_drain_stops_without_applying() {
    let harness = serve("secret").await;
    let (mut ws, _git, _agent) = with_busy_agent(&harness).await;
    harness.update.feed.offer(Some("1.2.0"));
    send_request(&mut ws, RequestId(70), Command::CheckForUpdate).await;
    expect_success(&mut ws, RequestId(70)).await;
    let apply = Command::ApplyUpdate {
        version: "1.2.0".into(),
        force: false,
    };
    send_request(&mut ws, RequestId(71), apply).await;
    expect_success(&mut ws, RequestId(71)).await;
    assert_eq!(
        harness.update.service.status().phase,
        kas_app::UpdatePhase::Draining
    );

    expect_done(&mut ws, RequestId(72), Command::Shutdown { force: true }).await;
    harness.update.service.tick().await;
    assert!(harness.shutdown.is_requested());
    assert_eq!(
        harness.update.service.status().phase,
        kas_app::UpdatePhase::Idle
    );
    assert_eq!(harness.update.installer_calls(), Vec::<String>::new());
}

#[tokio::test]
async fn keep_running_is_set_and_cleared_by_the_next_app() {
    let harness = serve("secret").await;
    let mut ws = app_session(&harness).await;
    assert_eq!(harness.shutdown.clients(), 1);

    let keep = Command::SetKeepRunning { keep_running: true };
    expect_done(&mut ws, RequestId(42), keep).await;
    assert!(harness.shutdown.keep_running());

    let _next = app_session(&harness).await;
    assert!(
        !harness.shutdown.keep_running(),
        "a new app session clears it"
    );
}

#[tokio::test]
async fn a_cli_client_does_not_clear_keep_running() {
    let harness = serve("secret").await;
    let mut app = app_session(&harness).await;
    let keep = Command::SetKeepRunning { keep_running: true };
    expect_done(&mut app, RequestId(43), keep).await;

    let _cli = client_session(&harness, "kas-cli").await;
    assert!(harness.shutdown.keep_running(), "a CLI visit keeps it");
}

/// A UI connection past `welcome`, as the app (`kas-ui`).
async fn app_session(harness: &UiHarness) -> WsStream {
    client_session(harness, "kas-ui").await
}

/// A UI connection past `welcome` from the named client.
async fn client_session(harness: &UiHarness, client: &str) -> WsStream {
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello_message("secret", client)).await;
    expect_welcome(&mut ws).await;
    ws
}

/// A session with one agent marked as working; the git folder must outlive the test.
async fn with_busy_agent(
    harness: &UiHarness,
) -> (WsStream, tempfile::TempDir, kas_protocol::Agent) {
    let mut ws = app_session(harness).await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let mut stored = stored_agent(harness, &agent.id).await;
    stored
        .apply(AgentCommand::TurnStarted)
        .expect("idle -> running");
    harness.deps.agents.save(&stored).await.expect("save agent");
    (ws, git, agent)
}

async fn pending_work(ws: &mut WsStream, id: RequestId) -> PendingWork {
    send_request(ws, id, Command::GetPendingWork).await;
    match expect_success(ws, id).await {
        Outcome::Success {
            output: CommandOutput::PendingWork { work },
        } => work,
        other => panic!("expected PendingWork, got {other:?}"),
    }
}

async fn expect_done(ws: &mut WsStream, id: RequestId, command: Command) {
    send_request(ws, id, command).await;
    match expect_success(ws, id).await {
        Outcome::Success {
            output: CommandOutput::Done,
        } => {}
        other => panic!("expected Done, got {other:?}"),
    }
}

async fn stored_agent(harness: &UiHarness, agent_id: &kas_protocol::AgentId) -> kas_domain::Agent {
    let id: DomainAgentId = agent_id.as_str().parse().expect("agent id");
    harness
        .deps
        .agents
        .get(id)
        .await
        .expect("load agent")
        .expect("agent exists")
}

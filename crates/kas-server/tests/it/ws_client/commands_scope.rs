//! UI command queue: owner kill/cancel without a project, and both-filters list.

use super::*;
use kas_app::testing::{FakeProcessScript, sample_model};
use kas_app::{ProjectScope, RunCommandRequest};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, AgentWorkspace, CommandClass,
    PermissionMode, RoleName, WaitMode,
};
use kas_protocol::{AgentId as WireAgentId, CommandId};
use std::time::Duration;

async fn start_heavy(
    harness: &UiHarness,
    project: kas_domain::ProjectId,
    argv: &[&str],
) -> kas_domain::CommandRun {
    let owned: Vec<String> = argv.iter().map(ToString::to_string).collect();
    let request = RunCommandRequest {
        wait: WaitMode::Detached,
        class: Some(CommandClass::Test),
        env: Vec::new(),
        cwd: None,
        agent: None,
        argv: owned,
        project,
        secrets: kas_app::ResolvedSecrets::empty(),
        task: None,
        description: None,
    };
    harness.commands.run(request).await.expect("run")
}

fn hanging() -> FakeProcessScript {
    FakeProcessScript {
        lines: vec!["line".into()],
        exit_code: 0,
        delay: Some(Duration::from_secs(60)),
        rss_bytes: Some(256),
        pid: Some(11),
    }
}

async fn expect_not_found(ws: &mut kas_server::testing::WsStream, id: RequestId) {
    loop {
        match recv_server(ws).await {
            ServerMessage::Response {
                id: got,
                outcome: Outcome::Failure { error },
            } => {
                assert_eq!(got, id);
                assert_eq!(error.code, ErrorCode::NotFound);
                return;
            }
            ServerMessage::Event { .. } => {}
            other => panic!("expected not found, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn list_commands_both_filters_hide_foreign_agent() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git_a = make_git_dir();
    let git_b = make_git_dir();
    let project_a = create_project(&mut ws, "Alpha", git_a.path().display().to_string()).await;
    let project_b = create_project(&mut ws, "Beta", git_b.path().display().to_string()).await;
    let agent_b = AgentId::from_uuid(harness.deps.ids.next_uuid());
    let mut agent = Agent::new(
        agent_b,
        project_b.as_str().parse().expect("project"),
        AgentName::new("beta").unwrap(),
        RoleName::new("core").unwrap(),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    agent.apply(AgentCommand::Start).unwrap();
    agent.set_workspace(AgentWorkspace::InPlace {
        cwd: git_b.path().to_path_buf(),
    });
    harness.deps.agents.save(&agent).await.expect("save");
    send_request(
        &mut ws,
        RequestId(40),
        Command::ListCommands {
            project: Some(project_a.clone()),
            agent: Some(WireAgentId::new(agent_b.to_string())),
            include_finished: false,
        },
    )
    .await;
    expect_not_found(&mut ws, RequestId(40)).await;
    send_request(
        &mut ws,
        RequestId(41),
        Command::ListCommands {
            project: Some(project_a),
            agent: Some(WireAgentId::new("00000000-0000-0000-0000-000000000099")),
            include_finished: false,
        },
    )
    .await;
    expect_not_found(&mut ws, RequestId(41)).await;
}

#[tokio::test]
async fn owner_kill_and_cancel_without_project_still_work() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git_a = make_git_dir();
    let git_b = make_git_dir();
    let _project_a = create_project(&mut ws, "Alpha", git_a.path().display().to_string()).await;
    let project_b = create_project(&mut ws, "Beta", git_b.path().display().to_string()).await;
    let project: kas_domain::ProjectId = project_b.as_str().parse().expect("project");
    harness
        .commands
        .set_limits(kas_app::CommandLimits {
            heavy_cap: 1,
            ..kas_app::CommandLimits::default()
        })
        .await
        .expect("limits");
    harness.command_runner.push_script(hanging());
    harness.command_runner.push_script(hanging());
    let running = start_heavy(&harness, project, &["cargo", "nextest", "run"]).await;
    let queued = start_heavy(
        &harness,
        project,
        &["cargo", "nextest", "run", "-p", "scope"],
    )
    .await;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        let run = harness
            .commands
            .get(ProjectScope::Owner, running.id())
            .expect("get");
        if matches!(run.status(), kas_domain::CommandStatus::Running { .. }) {
            break;
        }
        assert!(
            tokio::time::Instant::now() <= deadline,
            "{:?}",
            run.status()
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    send_request(
        &mut ws,
        RequestId(50),
        Command::CancelCommand {
            id: CommandId::new(queued.id().to_string()),
        },
    )
    .await;
    assert!(matches!(
        expect_success(&mut ws, RequestId(50)).await,
        Outcome::Success {
            output: CommandOutput::CommandRun { .. }
        }
    ));
    send_request(
        &mut ws,
        RequestId(51),
        Command::KillCommand {
            id: CommandId::new(running.id().to_string()),
            reason: Some("owner".into()),
        },
    )
    .await;
    assert!(matches!(
        expect_success(&mut ws, RequestId(51)).await,
        Outcome::Success {
            output: CommandOutput::CommandRun { .. }
        }
    ));
}

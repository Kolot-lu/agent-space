//! UI WebSocket coverage for command-queue protocol commands.

use super::*;
use kas_app::testing::FakeProcessScript;
use kas_app::{CommandFilter, CommandLimits as AppLimits, ProjectScope, RunCommandRequest};
use kas_domain::{CommandClass, CommandStatus, WaitMode};
use kas_protocol::{
    CommandId, CommandLimits, CommandStatus as WireStatus, Event, SystemLoadSnapshot,
};
use std::time::Duration;

pub(super) async fn create_command_project(
    ws: &mut kas_server::testing::WsStream,
    root: &std::path::Path,
) -> kas_protocol::ProjectId {
    send_request(
        ws,
        RequestId(1),
        Command::CreateProject {
            name: "CmdQueue".into(),
            path: root.display().to_string(),
            description: Some("ws command harness".into()),
            icon: None,
        },
    )
    .await;
    expect_project_response(ws, RequestId(1)).await
}

async fn await_running(
    service: &kas_app::CommandService,
    id: kas_domain::CommandId,
) -> kas_domain::CommandRun {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        let run = service.get(ProjectScope::Owner, id).expect("get");
        if matches!(run.status(), CommandStatus::Running { .. }) {
            return run;
        }
        assert!(
            tokio::time::Instant::now() <= deadline,
            "{:?}",
            run.status()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn long_script() -> FakeProcessScript {
    FakeProcessScript {
        lines: vec!["line-a".into(), "line-b".into()],
        exit_code: 0,
        delay: Some(Duration::from_secs(60)),
        rss_bytes: Some(512),
        pid: Some(42),
    }
}

pub(super) async fn seed_heavy_pair(
    harness: &UiHarness,
    project: kas_domain::ProjectId,
) -> (kas_domain::CommandRun, kas_domain::CommandRun) {
    harness.command_runner.push_script(long_script());
    harness.command_runner.push_script(long_script());
    harness
        .commands
        .set_limits(AppLimits {
            heavy_cap: 1,
            ..AppLimits::default()
        })
        .await
        .expect("set limits");
    let argvs: [&[&str]; 2] = [&["cargo", "test"], &["cargo", "test", "-p", "x"]];
    let mut runs = Vec::with_capacity(2);
    for argv in argvs {
        let run = harness
            .commands
            .run(RunCommandRequest {
                project,
                agent: None,
                argv: argv.iter().map(|part| (*part).to_owned()).collect(),
                cwd: None,
                class: Some(CommandClass::Test),
                wait: WaitMode::Detached,
                env: Vec::new(),
                secrets: kas_app::ResolvedSecrets::empty(),
                task: None,
                description: None,
            })
            .await
            .expect("run");
        runs.push(run);
        if runs.len() == 1 {
            await_running(&harness.commands, runs[0].id()).await;
        }
    }
    assert!(matches!(runs[1].status(), CommandStatus::Queued { .. }));
    (runs.remove(0), runs.remove(0))
}

async fn expect_command_saved(ws: &mut kas_server::testing::WsStream) -> CommandId {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline {
        match recv_server_timeout(ws, Duration::from_millis(100)).await {
            Some(ServerMessage::Event {
                event: Event::CommandSaved { run },
            }) => return run.id,
            Some(ServerMessage::Event { .. }) | None => {}
            Some(other) => panic!("unexpected frame: {other:?}"),
        }
    }
    panic!("CommandSaved event")
}

async fn assert_list_and_load(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
) {
    send_request(
        ws,
        RequestId(10),
        Command::ListCommands {
            project: Some(project),
            agent: None,
            include_finished: false,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Commands { commands },
    } = expect_success(ws, RequestId(10)).await
    else {
        panic!("expected Commands");
    };
    assert_eq!(commands.len(), 2);
    send_request(ws, RequestId(11), Command::GetSystemLoad).await;
    let Outcome::Success {
        output:
            CommandOutput::SystemLoad {
                snapshot:
                    SystemLoadSnapshot {
                        running_heavy,
                        queued,
                        ..
                    },
            },
    } = expect_success(ws, RequestId(11)).await
    else {
        panic!("expected SystemLoad");
    };
    assert_eq!(running_heavy, 1);
    assert_eq!(queued, 1);
}

async fn cancel_queued_after_move(ws: &mut kas_server::testing::WsStream, id: CommandId) {
    send_request(
        ws,
        RequestId(12),
        Command::MoveCommandToFront { id: id.clone() },
    )
    .await;
    assert!(matches!(
        expect_success(ws, RequestId(12)).await,
        Outcome::Success {
            output: CommandOutput::Done
        }
    ));
    send_request(ws, RequestId(13), Command::CancelCommand { id }).await;
    let Outcome::Success {
        output: CommandOutput::CommandRun { run: cancelled },
    } = expect_success(ws, RequestId(13)).await
    else {
        panic!("expected cancelled CommandRun");
    };
    assert!(matches!(cancelled.status, WireStatus::Cancelled { .. }));
}

async fn output_then_kill(ws: &mut kas_server::testing::WsStream, id: CommandId) {
    send_request(
        ws,
        RequestId(14),
        Command::GetCommandOutput {
            id: id.clone(),
            tail: Some(10),
        },
    )
    .await;
    assert!(matches!(
        expect_success(ws, RequestId(14)).await,
        Outcome::Success {
            output: CommandOutput::CommandLines { .. }
        }
    ));
    send_request(
        ws,
        RequestId(15),
        Command::KillCommand {
            id,
            reason: Some("test kill".into()),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::CommandRun { run: killed },
    } = expect_success(ws, RequestId(15)).await
    else {
        panic!("expected killed CommandRun");
    };
    assert!(matches!(killed.status, WireStatus::Killed { .. }));
}

#[tokio::test]
async fn panic_preview_and_panic_ws_round_trip() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    send_request(&mut ws, RequestId(20), Command::GetPanicPreview).await;
    match expect_success(&mut ws, RequestId(20)).await {
        Outcome::Success {
            output:
                CommandOutput::PanicPreview {
                    running_commands: 0,
                    queued_commands: 0,
                    agents,
                    projects,
                },
        } => {
            assert_eq!(agents, []);
            assert_eq!(projects, []);
        }
        other => panic!("expected empty PanicPreview, got {other:?}"),
    }
    send_request(&mut ws, RequestId(21), Command::Panic).await;
    match expect_success(&mut ws, RequestId(21)).await {
        Outcome::Success {
            output:
                CommandOutput::PanicReport {
                    killed_commands: 0,
                    cancelled_commands: 0,
                    paused_agents,
                    projects,
                    failures,
                },
        } => {
            assert_eq!(paused_agents, []);
            assert_eq!(projects, []);
            assert_eq!(failures, [] as [String; 0]);
        }
        other => panic!("expected empty PanicReport, got {other:?}"),
    }
}

#[tokio::test]
async fn command_queue_ws_round_trip() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let project = create_command_project(&mut ws, git.path()).await;
    let domain_project: kas_domain::ProjectId = project.as_str().parse().expect("project");
    let (first, second) = seed_heavy_pair(&harness, domain_project).await;
    let saved_id = expect_command_saved(&mut ws).await;
    assert_ne!(saved_id.as_str(), "");
    assert_list_and_load(&mut ws, project).await;
    cancel_queued_after_move(&mut ws, CommandId::new(second.id().to_string())).await;
    output_then_kill(&mut ws, CommandId::new(first.id().to_string())).await;
    let new_limits = CommandLimits {
        heavy_cap: 4,
        min_ram_available_percent: 12,
        max_cpu_percent: 88,
        act_ram_percent: 95,
        memory_policy: kas_protocol::MemoryPolicy::Ask,
    };
    send_request(
        &mut ws,
        RequestId(16),
        Command::SetCommandLimits {
            limits: new_limits.clone(),
        },
    )
    .await;
    assert!(matches!(
        expect_success(&mut ws, RequestId(16)).await,
        Outcome::Success {
            output: CommandOutput::Done
        }
    ));
    let (_, _, limits) = harness.commands.load();
    assert_eq!(limits.heavy_cap, new_limits.heavy_cap);
    assert!(
        harness
            .commands
            .list(CommandFilter {
                project: Some(domain_project),
                agent: None,
                include_finished: true,
            })
            .iter()
            .any(|run| run.status().is_finished())
    );
}

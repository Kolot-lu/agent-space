//! Panic: pause agents, stop commands; kill notices held via mailbox.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/live_graph.rs"]
mod live_graph;

use kas_app::ports::{CommandRunner, ProgressParsers, SettingsRepo, SystemMonitor};
use kas_app::testing::{
    FakeCommandRunner, FakeProcessScript, FakeProgressParsers, FakeSettingsRepo, FakeSystemMonitor,
    manual_governor,
};
use kas_app::{
    CommandDeps, CommandLimits, CommandService, MailboxNotifier, PanicService, ProjectScope,
    RunCommandRequest,
};
use kas_domain::{AgentStatus, CommandClass, CommandStatus, Killer, WaitMode};
use live_graph::{live_graph, spawn_running, spawn_worker};
use std::sync::Arc;
use std::time::Duration;

struct Fx {
    graph: live_graph::LiveGraph,
    commands: Arc<CommandService>,
    panic: Arc<PanicService>,
    runner: Arc<FakeCommandRunner>,
}

async fn fixture() -> Fx {
    let graph = live_graph("panic-demo").await;
    let runner = Arc::new(FakeCommandRunner::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_admitting_load();
    let settings = Arc::new(FakeSettingsRepo::new()) as Arc<dyn SettingsRepo>;
    let governor = manual_governor(Arc::clone(&settings), CommandLimits::default());
    let commands = CommandService::new(
        CommandDeps {
            runner: Arc::clone(&runner) as Arc<dyn CommandRunner>,
            monitor: monitor as Arc<dyn SystemMonitor>,
            parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
            clock: Arc::clone(&graph.deps.clock),
            ids: Arc::clone(&graph.deps.ids),
            bus: Arc::clone(&graph.deps.bus),
            deliverer: MailboxNotifier::new(
                Arc::clone(&graph.mailbox),
                Arc::clone(&graph.deps.agents),
            ),
            agents: Arc::clone(&graph.deps.agents),
            projects: Arc::clone(&graph.deps.projects),
            settings,
            storage: None,
            run_logs: None,
            output_bytes: None,
            journal: None,
            history: None,
        },
        governor,
    );
    let panic = PanicService::new(Arc::clone(&graph.agents), Arc::clone(&commands));
    Fx {
        graph,
        commands,
        panic,
        runner,
    }
}

async fn await_running(service: &CommandService, id: kas_domain::CommandId) {
    let started = tokio::time::Instant::now();
    loop {
        let status = service
            .get(ProjectScope::Owner, id)
            .unwrap()
            .status()
            .clone();
        if matches!(status, CommandStatus::Running { .. }) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "still not running: {status:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn run_heavy(
    fx: &Fx,
    agent: kas_domain::AgentId,
    argv: Vec<String>,
    wait: WaitMode,
) -> kas_domain::CommandRun {
    fx.commands
        .run(RunCommandRequest {
            project: fx.graph.project,
            agent: Some(agent),
            argv,
            cwd: None,
            class: Some(CommandClass::Test),
            wait,
            env: Vec::new(),
            secrets: kas_app::ResolvedSecrets::empty(),
            task: None,
            description: None,
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn panic_pauses_running_leaves_idle_stops_commands() {
    let fx = fixture().await;
    let running = spawn_running(&fx.graph, "runner").await;
    let idle = spawn_worker(&fx.graph, "idle").await;
    fx.commands
        .set_limits(CommandLimits {
            heavy_cap: 1,
            ..CommandLimits::default()
        })
        .await
        .unwrap();
    for pid in [7u32, 8] {
        fx.runner.push_script(FakeProcessScript::hanging(pid));
    }
    let active = run_heavy(
        &fx,
        running.id(),
        vec!["cargo".into(), "test".into()],
        WaitMode::Detached,
    )
    .await;
    await_running(&fx.commands, active.id()).await;
    let queued = run_heavy(
        &fx,
        running.id(),
        vec!["cargo".into(), "test".into(), "-p".into(), "x".into()],
        WaitMode::Notify,
    )
    .await;
    let prompts_before = fx
        .graph
        .connector
        .session(running.id())
        .unwrap()
        .record()
        .prompts;
    let report = fx.panic.panic().await;
    assert_eq!(report.paused.len(), 1);
    assert_eq!(report.paused[0].id(), running.id());
    assert_eq!(
        fx.graph
            .agents
            .get(ProjectScope::Owner, running.id())
            .await
            .unwrap()
            .status(),
        &AgentStatus::Paused
    );
    assert_eq!(
        fx.graph
            .agents
            .get(ProjectScope::Owner, idle.id())
            .await
            .unwrap()
            .status(),
        &AgentStatus::Idle
    );
    assert_eq!((report.cancelled_commands, report.killed_commands), (1, 1));
    assert!(matches!(
        fx.commands.get(ProjectScope::Owner, active.id()).unwrap().status(),
        CommandStatus::Killed { by: Killer::User, reason }
            if reason == "panic: all agent work stopped by the user"
    ));
    assert!(matches!(
        fx.commands
            .get(ProjectScope::Owner, queued.id())
            .unwrap()
            .status(),
        CommandStatus::Cancelled { by: Killer::User }
    ));
    assert_eq!(
        fx.graph
            .connector
            .session(running.id())
            .unwrap()
            .record()
            .prompts,
        prompts_before
    );
    let unread = fx.graph.mailbox.inbox(running.id(), true).await.unwrap();
    assert!(
        unread
            .iter()
            .any(|m| m.body().contains("was killed by the user"))
    );
    let second = fx.panic.panic().await;
    assert_eq!(second.paused, []);
    assert_eq!((second.killed_commands, second.cancelled_commands), (0, 0));
    assert_eq!(second.failures, [] as [String; 0]);
}

#[tokio::test]
async fn pause_all_collects_one_failure() {
    let fx = fixture().await;
    let ok = spawn_running(&fx.graph, "ok").await;
    let bad = spawn_running(&fx.graph, "bad").await;
    fx.graph
        .connector
        .session(bad.id())
        .unwrap()
        .fail_next_cancel();
    let report = fx.graph.agents.pause_all().await;
    assert_eq!(report.paused.len(), 1);
    assert_eq!(report.paused[0].id(), ok.id());
    assert_eq!(report.failures.len(), 1);
    assert_eq!(report.failures[0].0, bad.id());
    assert!(report.failures[0].1.contains("pause failed"));
}

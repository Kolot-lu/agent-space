use super::*;
use kas_app::ports::{CommandLimits, SessionPolicy};
use kas_app::testing::{FakeSettingsRepo, FakeSystemMonitor, manual_governor};
use kas_app::{SessionPorts, SessionService};
use kas_domain::{SleepReason, Task, TaskCommand, TaskId, TaskSpec, TaskTitle};
use std::time::Duration;

struct Sessions {
    fx: Fixture,
    clock: Arc<kas_app::testing::FixedClock>,
    monitor: Arc<FakeSystemMonitor>,
    agents: Arc<AgentService>,
    service: Arc<SessionService>,
    project: kas_domain::Project,
    _git: tempfile::TempDir,
}

async fn sessions() -> Sessions {
    let (fx, clock) = clocked_fixture();
    let (git, project) = create_project(&fx).await.unwrap();
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_load(FakeSystemMonitor::load_with_ram(40));
    let settings = Arc::new(FakeSettingsRepo::new()) as Arc<dyn kas_app::SettingsRepo>;
    let agents = Arc::new(agents(&fx));
    let service = SessionService::new(SessionPorts {
        deps: fx.deps.clone(),
        agents: Arc::clone(&agents),
        mailbox: mailbox(&fx),
        settings: Arc::clone(&settings),
        monitor: Arc::clone(&monitor) as Arc<dyn kas_app::SystemMonitor>,
        governor: manual_governor(settings, CommandLimits::default()),
    })
    .await
    .unwrap();
    Sessions {
        fx,
        clock,
        monitor,
        agents,
        service,
        project,
        _git: git,
    }
}

async fn spawn_named(s: &Sessions, name: &str, kind: AgentKind) -> Agent {
    spawn_kind(&s.agents, s.project.id(), name, kind).await
}

async fn status(s: &Sessions, id: AgentId) -> AgentStatus {
    agent_row(&s.agents, id).await.status().clone()
}

async fn task_with(s: &Sessions, assignee: AgentId, commands: &[TaskCommand]) -> Task {
    let mut task = Task::new(
        TaskId::from_uuid(s.fx.deps.ids.next_uuid()),
        s.project.id(),
        TaskTitle::new("work").unwrap(),
        TaskSpec::default(),
        RoleName::new("core").unwrap(),
    );
    task.assign(Some(assignee));
    for command in commands {
        task.apply(*command).unwrap();
    }
    s.fx.deps.tasks.save(&task).await.unwrap();
    task
}

/// Saves an approved task of `assignee` and tells the service about it.
async fn approve_task_of(s: &Sessions, assignee: AgentId) {
    let approve = [
        TaskCommand::Start,
        TaskCommand::SubmitForReview,
        TaskCommand::Approve,
    ];
    let task = task_with(s, assignee, &approve).await;
    s.service.on_event(&AppEvent::TaskSaved { task }).await;
}

#[tokio::test]
async fn approved_task_puts_its_worker_to_sleep_after_the_grace() {
    let s = sessions().await;
    let worker = spawn_named(&s, "done", AgentKind::Worker).await;
    approve_task_of(&s, worker.id()).await;
    s.clock.advance(Duration::from_secs(10));
    s.service.tick().await;
    assert_eq!(status(&s, worker.id()).await, AgentStatus::Idle);
    s.clock.advance(Duration::from_secs(25));
    s.service.tick().await;
    assert_eq!(status(&s, worker.id()).await, AgentStatus::Asleep);
}

#[tokio::test]
async fn approved_task_keeps_a_worker_with_other_active_work_awake() {
    let s = sessions().await;
    let worker = spawn_named(&s, "busy", AgentKind::Worker).await;
    task_with(&s, worker.id(), &[TaskCommand::Start]).await;
    approve_task_of(&s, worker.id()).await;
    s.clock.advance(Duration::from_mins(5));
    s.service.tick().await;
    assert_eq!(status(&s, worker.id()).await, AgentStatus::Idle);
}

#[tokio::test]
async fn approved_task_never_sleeps_a_coordinator() {
    let s = sessions().await;
    let lead = spawn_named(&s, "lead", AgentKind::Coordinator).await;
    approve_task_of(&s, lead.id()).await;
    s.clock.advance(Duration::from_mins(5));
    s.service.tick().await;
    assert_eq!(status(&s, lead.id()).await, AgentStatus::Idle);
}

#[tokio::test]
async fn idle_timeout_applies_per_kind_and_zero_means_never() {
    let s = sessions().await;
    let worker = spawn_named(&s, "worker", AgentKind::Worker).await;
    let lead = spawn_named(&s, "lead", AgentKind::Coordinator).await;
    s.clock.advance(Duration::from_mins(16));
    s.service.tick().await;
    assert_eq!(status(&s, worker.id()).await, AgentStatus::Asleep);
    assert_eq!(status(&s, lead.id()).await, AgentStatus::Idle);
    s.service
        .set_policy(SessionPolicy {
            coordinator_idle_minutes: 0,
            ..SessionPolicy::default()
        })
        .await
        .unwrap();
    s.clock.advance(Duration::from_hours(1));
    s.service.tick().await;
    assert_eq!(status(&s, lead.id()).await, AgentStatus::Idle);
    let events = s.fx.deps.event_log.tail(worker.id(), 0, 100).await.unwrap();
    assert!(events.iter().any(|event| matches!(
        event.kind,
        kas_domain::AgentEventKind::SessionClosed {
            reason: SleepReason::IdleTimeout { minutes: 15 }
        }
    )));
}

#[tokio::test]
async fn low_memory_sleeps_idle_workers_and_notes_the_coordinator_once() {
    let s = sessions().await;
    let lead = spawn_named(&s, "lead", AgentKind::Coordinator).await;
    let idle = spawn_named(&s, "idle", AgentKind::Worker).await;
    let fresh_worker = {
        s.clock.advance(Duration::from_secs(90));
        spawn_named(&s, "fresh", AgentKind::Worker).await
    };
    let busy = spawn_named(&s, "busy", AgentKind::Worker).await;
    s.agents
        .send_input(kas_app::ProjectScope::Owner, busy.id(), "work".into())
        .await
        .unwrap();
    s.monitor.set_load(FakeSystemMonitor::load_with_ram(92));
    s.service.tick().await;
    assert_eq!(status(&s, idle.id()).await, AgentStatus::Asleep);
    assert_eq!(status(&s, fresh_worker.id()).await, AgentStatus::Idle);
    assert_eq!(status(&s, busy.id()).await, AgentStatus::Running);
    assert_eq!(status(&s, lead.id()).await, AgentStatus::Idle);

    s.clock.advance(Duration::from_secs(90));
    s.service.tick().await;
    assert_eq!(status(&s, fresh_worker.id()).await, AgentStatus::Asleep);
    let notes = fx_notes(&s, lead.id());
    assert_eq!(notes.len(), 1, "one note per crossing: {notes:?}");
    assert!(notes[0].contains("Memory at"), "{notes:?}");
    assert!(
        notes[0].contains("1 idle agents went to sleep"),
        "{notes:?}"
    );
}

#[tokio::test]
async fn low_memory_notes_come_at_most_once_per_quarter_hour() {
    let s = sessions().await;
    s.service
        .set_policy(SessionPolicy {
            coordinator_idle_minutes: 0,
            ..SessionPolicy::default()
        })
        .await
        .unwrap();
    let lead = spawn_named(&s, "lead", AgentKind::Coordinator).await;
    // A coordinator that works stays awake however long memory is short.
    s.agents
        .send_input(kas_app::ProjectScope::Owner, lead.id(), "work".into())
        .await
        .unwrap();
    spawn_named(&s, "one", AgentKind::Worker).await;
    s.clock.advance(Duration::from_secs(90));
    s.monitor.set_load(FakeSystemMonitor::load_with_ram(92));
    s.service.tick().await;
    assert_eq!(memory_notes(&s).await, 1);

    // Memory recovers and runs short again: agents sleep again, the coordinator is not told.
    s.monitor.set_load(FakeSystemMonitor::load_with_ram(40));
    s.service.tick().await;
    let two = spawn_named(&s, "two", AgentKind::Worker).await;
    s.clock.advance(Duration::from_secs(90));
    s.monitor.set_load(FakeSystemMonitor::load_with_ram(92));
    s.service.tick().await;
    assert_eq!(status(&s, two.id()).await, AgentStatus::Asleep);
    assert_eq!(memory_notes(&s).await, 1);

    s.clock.advance(Duration::from_mins(15));
    let three = spawn_named(&s, "three", AgentKind::Worker).await;
    s.clock.advance(Duration::from_secs(90));
    s.service.tick().await;
    assert_eq!(status(&s, three.id()).await, AgentStatus::Asleep);
    assert_eq!(memory_notes(&s).await, 2);
}

/// Memory notes the coordinator was sent, delivered or waiting.
async fn memory_notes(s: &Sessions) -> usize {
    s.fx.deps
        .messages
        .list_by_project(s.project.id(), 100)
        .await
        .unwrap()
        .iter()
        .filter(|message| message.subject() == "Memory")
        .count()
}

fn fx_notes(s: &Sessions, to: AgentId) -> Vec<String> {
    s.fx.deliverer
        .recorded()
        .into_iter()
        .filter(|(agent, _)| *agent == to)
        .map(|(_, text)| text)
        .collect()
}

/// A [`kas_app::PreviewService`] that sees one dev server owned by `agent`'s process tree.
async fn serving_preview(s: &Sessions, agent: AgentId) -> Arc<kas_app::PreviewService> {
    use kas_app::testing::{FakeAgentRoots, FakeListening, FakeProcesses};
    let roots = Arc::new(FakeAgentRoots::default());
    roots.set(vec![kas_app::AgentRoot {
        agent,
        pids: vec![100],
        dirs: Vec::new(),
    }]);
    let procs = Arc::new(FakeProcesses::default());
    procs.set(100, 1, None, &["agent"]);
    procs.set(300, 100, None, &["node", "/p/.bin/vite", "--port", "5173"]);
    let listening = Arc::new(FakeListening::default());
    listening.set(vec![kas_app::ListeningSocket {
        pid: 300,
        port: 5173,
        bind: kas_domain::BindScope::Loopback,
    }]);
    let preview = kas_app::PreviewService::new(
        s.fx.deps.clone(),
        kas_app::PreviewPorts {
            listening: listening as _,
            procs: procs as _,
            roots: roots as _,
        },
        kas_app::Exclusions::new(None, []),
    );
    assert!(preview.scan().await.unwrap());
    preview
}

#[tokio::test]
async fn idle_timeout_keeps_an_agent_with_a_preview_server_awake() {
    let s = sessions().await;
    let serving = spawn_named(&s, "serving", AgentKind::Worker).await;
    let plain = spawn_named(&s, "plain", AgentKind::Worker).await;
    let preview = serving_preview(&s, serving.id()).await;
    s.agents.bind_preview(&preview);
    s.clock.advance(Duration::from_mins(16));
    s.service.tick().await;
    assert_eq!(status(&s, serving.id()).await, AgentStatus::Idle);
    assert_eq!(status(&s, plain.id()).await, AgentStatus::Asleep);
    let slots = s.service.slots_view().await.unwrap();
    assert_eq!(slots.kept_awake, vec![serving.id()]);
    assert_eq!(slots.asleep, 1);
}

//! Fixture for the [`PreviewService`] tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::testing::{
    FakeAgentRoots, FakeListening, FakeProcesses, FakeScreenshotTaker, FixedClock,
    InMemoryPreviewRepo, RecordingEventBus, save_named_agent,
};
use kas_app::{
    AgentRoot, AppEvent, Deps, EventBus, Exclusions, ListeningSocket, PreviewPorts, PreviewServer,
    PreviewService, ProjectScope, ScreenshotPorts,
};
use kas_domain::{
    AgentId, AgentKind, BindScope, CommandClass, CommandId, CommandOrigin, CommandRun, CommandStep,
    ProjectId, WaitMode,
};
use std::path::PathBuf;
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

pub(crate) struct Fx {
    pub service: Arc<PreviewService>,
    pub listening: Arc<FakeListening>,
    pub procs: Arc<FakeProcesses>,
    pub roots: Arc<FakeAgentRoots>,
    pub bus: Arc<RecordingEventBus>,
    pub clock: Arc<FixedClock>,
    pub a: AgentId,
    pub b: AgentId,
    pub deps: Deps,
    pub taker: Arc<FakeScreenshotTaker>,
    pub repo: Arc<InMemoryPreviewRepo>,
    rooted: std::sync::Mutex<Vec<AgentRoot>>,
}

pub(crate) async fn fixture() -> Fx {
    let bus = Arc::new(RecordingEventBus::new());
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    let mut deps = kas_app::testing::rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn EventBus>);
    deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::Clock>;
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let a = save_named_agent(&deps, project, "alpha", AgentKind::Worker).await;
    let b = save_named_agent(&deps, project, "beta", AgentKind::Worker).await;
    let listening = Arc::new(FakeListening::default());
    let procs = Arc::new(FakeProcesses::default());
    let roots = Arc::new(FakeAgentRoots::default());
    let taker = Arc::new(FakeScreenshotTaker::new(b"\x89PNG fake"));
    let repo = Arc::new(InMemoryPreviewRepo::new());
    let service = PreviewService::new(
        deps.clone(),
        PreviewPorts {
            listening: Arc::clone(&listening) as _,
            procs: Arc::clone(&procs) as _,
            roots: Arc::clone(&roots) as _,
        },
        Exclusions::new(Some(150), [7777]),
    );
    service.attach_screenshots(ScreenshotPorts {
        repo: Arc::clone(&repo) as _,
        taker: Arc::clone(&taker) as _,
        device_name: "test-device".into(),
    });
    Fx {
        service,
        listening,
        procs,
        roots,
        bus,
        clock,
        a,
        b,
        deps,
        taker,
        repo,
        rooted: std::sync::Mutex::new(Vec::new()),
    }
}

impl Fx {
    /// Declares an agent's root pids and directories (replaces its earlier entry).
    pub(crate) fn root(&self, agent: AgentId, pids: &[u32], dirs: &[&str]) {
        let mut rooted = self.rooted.lock().unwrap();
        rooted.retain(|root| root.agent != agent);
        rooted.push(AgentRoot {
            agent,
            pids: pids.to_vec(),
            dirs: dirs.iter().map(PathBuf::from).collect(),
        });
        self.roots.set(rooted.clone());
    }

    /// Owner-scoped list for `agent`.
    pub(crate) async fn list(&self, agent: AgentId) -> Vec<PreviewServer> {
        self.service
            .list(ProjectScope::Owner, agent)
            .await
            .expect("list")
    }

    pub(crate) fn published(&self) -> Vec<AppEvent> {
        self.bus.published()
    }

    /// Server lists of every `PreviewServersChanged` published for `agent`, oldest first.
    pub(crate) fn changes(&self, agent: AgentId) -> Vec<Vec<PreviewServer>> {
        self.published()
            .into_iter()
            .filter_map(|event| match event {
                AppEvent::PreviewServersChanged {
                    agent: seen,
                    servers,
                } if seen == agent => Some(servers),
                _ => None,
            })
            .collect()
    }
}

pub(crate) fn socket(pid: u32, port: u16, bind: BindScope) -> ListeningSocket {
    ListeningSocket { pid, port, bind }
}

fn command_run(
    agent: AgentId,
    id: u128,
    class: CommandClass,
    step: Option<CommandStep>,
) -> AppEvent {
    let now = OffsetDateTime::UNIX_EPOCH;
    let mut run = CommandRun::new(
        CommandId::from_uuid(Uuid::from_u128(id)),
        ProjectId::from_uuid(Uuid::from_u128(1)),
        Some(agent),
        CommandOrigin::RunCommand,
        vec!["npm".into(), "run".into(), "dev".into()],
        std::env::temp_dir(),
        class,
        WaitMode::Notify,
        now,
    )
    .expect("run");
    if let Some(step) = step {
        run.apply(step, now).expect("step");
    }
    AppEvent::CommandSaved { run }
}

pub(crate) fn queued_command(agent: AgentId) -> AppEvent {
    command_run(agent, 7, CommandClass::Build, None)
}

pub(crate) fn running_command(agent: AgentId, pid: u32) -> AppEvent {
    running_command_of(agent, pid, CommandClass::Build)
}

pub(crate) fn running_command_of(agent: AgentId, pid: u32, class: CommandClass) -> AppEvent {
    command_run(agent, 7, class, Some(CommandStep::Start { pid: Some(pid) }))
}

pub(crate) fn finished_command(agent: AgentId) -> AppEvent {
    let mut event = running_command(agent, 1);
    if let AppEvent::CommandSaved { run } = &mut event {
        run.apply(CommandStep::Exit { code: 0 }, OffsetDateTime::UNIX_EPOCH)
            .expect("exit");
    }
    event
}

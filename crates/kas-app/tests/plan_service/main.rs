//! [`PlanService`] tests on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod events;
mod forecast;
mod paths;
mod rules;
mod scope;
mod task_plan;
mod tracking;
mod views;

#[path = "../support/same_missing.rs"]
mod same_missing;

use kas_app::ports::PlanRepo;
use kas_app::testing::{
    FakeConnector, FakePlanRepo, FakeWorkspace, FixedClock, RecordingEventBus, memory_deps,
    memory_deps_with_mcp, sample_model,
};
use kas_app::{
    AgentService, AppError, Delay, Deps, EventBus, MailboxService, NoopDeliverer, PlanService,
    ProjectService, ReviewService, TaskService,
};
use kas_domain::{
    AgentKind, AgentName, NodeInput, PermissionMode, PhaseInput, PlanNode, PlanNodeId,
    PlanNodeKind, ProjectId, RoleName, Task, TaskId, TaskSpec, TaskTitle,
};
use std::path::PathBuf;
use std::sync::Arc;
use time::OffsetDateTime;

pub(crate) struct Fixture {
    pub(crate) delay: Arc<HoldDelay>,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) project: ProjectId,
    pub(crate) tasks: TaskService,
    pub(crate) service: PlanService,
    pub(crate) plans: Arc<FakePlanRepo>,
    pub(crate) records: Arc<dyn kas_app::ports::MemoryRepo>,
    pub(crate) clock: Arc<FixedClock>,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) deps: Deps,
    _git: tempfile::TempDir,
}

pub(crate) fn memory_records() -> Arc<dyn kas_app::ports::MemoryRepo> {
    kas_app::testing::MemoryFakes::new().records as Arc<dyn kas_app::ports::MemoryRepo>
}

pub(crate) fn input(kind: PlanNodeKind, parent: Option<PlanNodeId>, title: &str) -> NodeInput {
    NodeInput {
        order: None,
        repo: None,
        decisions: Vec::new(),
        paths: Vec::new(),
        stack: Vec::new(),
        description: String::new(),
        title: title.into(),
        parent,
        kind,
    }
}

pub(crate) fn phase_input(number: Option<u32>, name: &str) -> PhaseInput {
    PhaseInput {
        number,
        name: name.into(),
        goal: String::new(),
        exit_criteria: Vec::new(),
    }
}

pub(crate) async fn fixture(name: &str) -> Fixture {
    fixture_named(name, Arc::new(RecordingEventBus::new())).await
}

pub(crate) async fn fixture_named(name: &str, bus: Arc<RecordingEventBus>) -> Fixture {
    fixture_ready(name, bus, None).await
}

pub(crate) async fn fixture_mcp(name: &str) -> Fixture {
    fixture_ready(
        name,
        Arc::new(RecordingEventBus::new()),
        Some(Arc::new(kas_app::testing::FakeMcpAccess::new())),
    )
    .await
}

async fn fixture_ready(
    name: &str,
    bus: Arc<RecordingEventBus>,
    mcp: Option<Arc<kas_app::testing::FakeMcpAccess>>,
) -> Fixture {
    let connector = Arc::new(FakeConnector::new());
    let delay = Arc::new(HoldDelay::new());
    let (deps, clock, git, project) = clocked_deps(
        name,
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector),
        mcp,
    )
    .await;
    let plans = Arc::new(FakePlanRepo::new());
    let records = memory_records();
    Fixture {
        service: PlanService::with_delay(
            deps.clone(),
            Arc::clone(&plans) as Arc<dyn PlanRepo>,
            Arc::clone(&records),
            Arc::clone(&delay) as Arc<dyn Delay>,
        ),
        tasks: TaskService::new(deps.clone()),
        deps,
        bus,
        clock,
        plans,
        records,
        project,
        delay,
        connector,
        _git: git,
    }
}

pub(crate) async fn upsert(
    fx: &Fixture,
    kind: PlanNodeKind,
    parent: Option<PlanNodeId>,
    title: &str,
) -> PlanNode {
    fx.service
        .upsert_node(fx.project, None, input(kind, parent, title))
        .await
        .expect("upsert")
}

pub(crate) fn is_validation(err: &AppError) -> bool {
    matches!(err, AppError::Validation(_))
}

pub(crate) fn is_not_found(err: &AppError) -> bool {
    matches!(err, AppError::NotFound { .. })
}

pub(crate) async fn make_task(fx: &Fixture, title: &str) -> Task {
    let task_title = TaskTitle::new(title).expect("title");
    let role = RoleName::new("core").expect("role");
    fx.tasks
        .create(fx.project, task_title, TaskSpec::default(), role)
        .await
        .expect("task")
}

pub(crate) async fn load_task(fx: &Fixture, id: TaskId) -> Task {
    fx.deps.tasks.get(id).await.expect("get").expect("row")
}

pub(crate) async fn save_task(fx: &Fixture, task: &Task) {
    fx.deps.tasks.save(task).await.expect("save");
}

/// Parks trailing `PlanChanged` until the test releases it.
pub(crate) struct HoldDelay {
    released: tokio::sync::watch::Sender<bool>,
    wait: tokio::sync::watch::Receiver<bool>,
}

impl HoldDelay {
    pub(crate) fn new() -> Self {
        let (released, wait) = tokio::sync::watch::channel(false);
        Self { released, wait }
    }

    pub(crate) fn release(&self) {
        let _ = self.released.send(true);
    }
}

#[async_trait::async_trait]
impl Delay for HoldDelay {
    async fn wait(&self, _duration: std::time::Duration) {
        let mut wait = self.wait.clone();
        while !*wait.borrow() {
            if wait.changed().await.is_err() {
                return;
            }
        }
    }
}

pub(crate) async fn link_nodes(deps: &Deps, id: TaskId, nodes: Vec<PlanNodeId>) {
    let mut stored = deps.tasks.get(id).await.expect("get").expect("row");
    stored.set_nodes(nodes).expect("nodes");
    deps.tasks.save(&stored).await.expect("save");
}

pub(crate) fn plan_changed_count(bus: &RecordingEventBus, project: ProjectId) -> usize {
    bus.published()
        .into_iter()
        .filter(
            |event| matches!(event, kas_app::AppEvent::PlanChanged { project: seen } if *seen == project),
        )
        .count()
}

pub(crate) async fn wait_plan_changed(bus: &Arc<dyn EventBus>, project: ProjectId) {
    let mut stream = bus.subscribe();
    let event = tokio::time::timeout(std::time::Duration::from_secs(1), async {
        loop {
            match stream.next().await {
                Some(kas_app::AppEvent::PlanChanged { project: seen }) if seen == project => {
                    return;
                }
                Some(_) => {}
                None => unreachable!("bus closed"),
            }
        }
    })
    .await;
    assert!(event.is_ok(), "expected PlanChanged");
}

pub(crate) async fn clocked_deps(
    name: &str,
    bus: Arc<dyn kas_app::EventBus>,
    connector: Arc<FakeConnector>,
    mcp: Option<Arc<kas_app::testing::FakeMcpAccess>>,
) -> (Deps, Arc<FixedClock>, tempfile::TempDir, ProjectId) {
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    let workspace = Arc::new(FakeWorkspace::new(PathBuf::from("fake-plan-wt")));
    let mut deps = match mcp {
        Some(mcp) => memory_deps_with_mcp(
            bus,
            Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
            workspace,
            mcp as Arc<dyn kas_app::ports::McpAccess>,
        ),
        None => memory_deps(
            bus,
            connector as Arc<dyn kas_app::AgentConnector>,
            workspace,
        ),
    };
    deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::ports::Clock>;
    let git = tempfile::tempdir().expect("tempdir");
    kas_app::testing::write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(deps.clone())
        .create(kas_app::testing::monogram_new_project(
            name,
            git.path().to_path_buf(),
        ))
        .await
        .expect("project");
    (deps, clock, git, project.id())
}

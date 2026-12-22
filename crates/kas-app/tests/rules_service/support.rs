//! Fixture for rule service, pack and event tests.

use kas_app::ports::{MemoryRepo, PlanRepo, RuleRepo};
use kas_app::services::{ContextService, MemoryService, RulesService, TaskService};
use kas_app::testing::{
    FakePlanRepo, FakeRepoFiles, FakeRuleRepo, FixedClock, MemoryFakes, RecordingEventBus,
    rejecting_memory_deps, sample_model,
};
use kas_app::{AppEvent, Clock, RuleInput};
use kas_domain::test_support::abs_path;
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, BlobHash, MemoryQuery, MessageKind, NodeInput,
    PermissionMode, PlanNode, PlanNodeId, PlanNodeKind, Project, ProjectId, ProjectName, RepoId,
    RoleName, RuleGlob, RuleScope, RuleSource, SearchKind, Sender, Task, TaskSpec, TaskTitle,
};
use std::sync::Arc;
use time::OffsetDateTime;

pub(crate) struct Fx {
    pub deps: kas_app::Deps,
    pub bus: Arc<RecordingEventBus>,
    pub clock: Arc<FixedClock>,
    pub files: Arc<FakeRepoFiles>,
    pub memory: Arc<MemoryService>,
    pub rules: Arc<RulesService>,
    pub context: ContextService,
    pub tasks: TaskService,
    pub plans: Arc<FakePlanRepo>,
    pub project: ProjectId,
    pub proposer: AgentId,
}

pub(crate) async fn fx() -> Fx {
    let bus = Arc::new(RecordingEventBus::new());
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    let mut deps = rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn kas_app::EventBus>);
    deps.clock = Arc::clone(&clock) as Arc<dyn Clock>;
    let plans = Arc::new(FakePlanRepo::new());
    let fakes = MemoryFakes::new();
    let files = Arc::clone(&fakes.files);
    let memory = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
    let rule_repo = FakeRuleRepo::new(Arc::clone(&fakes.records) as Arc<dyn MemoryRepo>);
    let rules = Arc::new(
        RulesService::new(
            deps.clone(),
            fakes.deps(),
            Arc::new(rule_repo) as Arc<dyn RuleRepo>,
        )
        .with_plans(Arc::clone(&plans) as Arc<dyn PlanRepo>),
    );
    let context = ContextService::new(deps.clone(), Arc::clone(&memory))
        .with_plans(Arc::clone(&plans) as Arc<dyn PlanRepo>)
        .with_rules(Arc::clone(&rules));
    let project = store_project(&deps).await;
    let coord = seed_agent(&deps, project, "coord", "lead", AgentKind::Coordinator).await;
    let proposer = seed_agent(&deps, project, "worker", "core", AgentKind::Worker).await;
    let _ = coord;
    Fx {
        deps: deps.clone(),
        bus,
        clock,
        files,
        memory,
        rules,
        context,
        tasks: TaskService::new(deps),
        plans,
        project,
        proposer,
    }
}

async fn store_project(deps: &kas_app::Deps) -> ProjectId {
    let id = ProjectId::from_uuid(deps.ids.next_uuid());
    let mut project = Project::new(
        id,
        ProjectName::new("Rules").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    let root = abs_path("rules-service-root");
    project.set_root(root.clone()).expect("root");
    let repo = kas_app::testing::main_repo(RepoId::from_uuid(deps.ids.next_uuid()), id, root);
    project.set_repos(vec![repo]).expect("repos");
    deps.projects.save(&project).await.expect("project");
    id
}

async fn seed_agent(
    deps: &kas_app::Deps,
    project: ProjectId,
    name: &str,
    role: &str,
    kind: AgentKind,
) -> AgentId {
    let agent = Agent::new(
        AgentId::from_uuid(deps.ids.next_uuid()),
        project,
        AgentName::new(name).expect("agent name"),
        RoleName::new(role).expect("agent role"),
        kind,
        sample_model(),
        PermissionMode::Manual,
    );
    deps.agents.save(&agent).await.expect("agent");
    agent.id()
}

pub(crate) fn input(title: &str, body: &str, scope: RuleScope) -> RuleInput {
    RuleInput {
        title: title.into(),
        body: body.into(),
        scope,
        tags: Vec::new(),
        reason: Some("needed".into()),
    }
}

pub(crate) fn agent_sender(id: AgentId) -> Sender {
    Sender::Agent { id }
}

pub(crate) async fn propose(fx: &Fx, title: &str, scope: RuleScope) -> kas_app::RuleView {
    fx.rules
        .propose(
            fx.project,
            agent_sender(fx.proposer),
            RuleSource::Agent,
            input(title, title, scope),
        )
        .await
        .expect("propose")
}

pub(crate) async fn activate(fx: &Fx, title: &str, scope: RuleScope) -> kas_app::RuleView {
    let proposed = propose(fx, title, scope).await;
    fx.rules
        .approve(fx.project, proposed.record.id(), None)
        .await
        .expect("approve")
}

pub(crate) async fn save_node(
    fx: &Fx,
    parent: Option<PlanNodeId>,
    kind: PlanNodeKind,
    title: &str,
) -> PlanNode {
    let input = NodeInput {
        kind,
        parent,
        title: title.to_owned(),
        description: format!("{title} scope"),
        stack: Vec::new(),
        paths: Vec::new(),
        decisions: Vec::new(),
        repo: None,
        order: Some(0),
    };
    let node = PlanNode::new(
        PlanNodeId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        input,
        0,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("node");
    fx.plans.save_node(&node).await.expect("save node");
    node
}

/// Activates the Project, Role, Module and Glob rules used by pack and target tests.
pub(crate) async fn activate_matching_rules(fx: &Fx, module: PlanNodeId) {
    activate(fx, "Project rule", RuleScope::Project).await;
    activate(
        fx,
        "Core rule",
        RuleScope::Role(RoleName::new("core").expect("role")),
    )
    .await;
    activate(fx, "Module rule", RuleScope::Module(module)).await;
    activate(fx, "Glob rule", glob("crates/**")).await;
    activate(
        fx,
        "Ui rule",
        RuleScope::Role(RoleName::new("ui").expect("role")),
    )
    .await;
}

pub(crate) async fn task_with(fx: &Fx, nodes: Vec<PlanNodeId>, files: &[&str]) -> Task {
    let task = fx
        .tasks
        .create(
            fx.project,
            TaskTitle::new("core work").expect("title"),
            TaskSpec {
                description: "apply rules".into(),
                steps: Vec::new(),
                files: files.iter().map(|path| (*path).to_owned()).collect(),
                acceptance: Vec::new(),
            },
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("task");
    let mut task = task;
    task.set_nodes(nodes).expect("nodes");
    fx.deps.tasks.save(&task).await.expect("save");
    task
}

pub(crate) fn glob(pattern: &str) -> RuleScope {
    RuleScope::Glob(RuleGlob::new(pattern).expect("glob"))
}

pub(crate) fn rules_changed(fx: &Fx) -> usize {
    fx.bus
        .published()
        .into_iter()
        .filter(
            |event| matches!(event, AppEvent::RulesChanged { project } if *project == fx.project),
        )
        .count()
}

pub(crate) async fn question_count(fx: &Fx) -> usize {
    question_bodies(fx).await.len()
}

pub(crate) async fn question_bodies(fx: &Fx) -> Vec<String> {
    fx.deps
        .messages
        .list_by_project(fx.project, 50)
        .await
        .expect("messages")
        .into_iter()
        .filter(|message| message.kind() == MessageKind::Question)
        .map(|message| message.body().to_owned())
        .collect()
}

pub(crate) fn tracked_file(path: &str) -> (String, BlobHash) {
    (
        path.to_owned(),
        BlobHash::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").expect("hash"),
    )
}

pub(crate) async fn search_titles(fx: &Fx, text: &str) -> Vec<String> {
    let mut query = MemoryQuery::new(text);
    query.kinds = vec![SearchKind::Rule];
    query.limit = 20;
    fx.memory
        .search(fx.project, query)
        .await
        .expect("search")
        .hits
        .into_iter()
        .map(|hit| hit.title)
        .collect()
}

pub(crate) fn titles(views: &[kas_app::RuleView]) -> Vec<String> {
    views
        .iter()
        .map(|view| view.record.title().to_owned())
        .collect()
}

/// Every rule of the fixture project, whatever its status, tag or scope.
pub(crate) async fn list_all(fx: &Fx) -> Vec<kas_app::RuleView> {
    fx.rules
        .list(
            fx.project,
            kas_app::RuleFilter {
                statuses: Vec::new(),
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("list")
}

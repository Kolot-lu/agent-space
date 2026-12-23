//! Shared fixture for [`OverlapService`] tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

#[path = "../support/live_graph.rs"]
mod live_graph;
#[path = "../support/two_repos.rs"]
mod two_repos;

use kas_app::testing::{FakeWorkspace, RecordingDeliverer};
use kas_app::{MessageDeliverer, OverlapService, ProjectScope, TaskService};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, PermissionMode, RepoCheckout, RepoId,
    RoleName, Task, TaskCommand, TaskSpec, TaskTitle,
};
use live_graph::live_graph;
use std::path::PathBuf;
use std::sync::Arc;
use two_repos::attach_backend_and_frontend;

pub(crate) struct Fixture {
    pub service: Arc<OverlapService>,
    pub tasks: TaskService,
    pub workspace: Arc<FakeWorkspace>,
    pub deliverer: Arc<RecordingDeliverer>,
    pub deps: kas_app::Deps,
    pub project: kas_domain::ProjectId,
    pub coord: AgentId,
}

pub(crate) async fn fixture() -> Fixture {
    let graph = live_graph("ov-svc").await;
    let workspace = Arc::new(FakeWorkspace::new(PathBuf::from("fake-ov-wt")));
    let mut deps = graph.deps.clone();
    deps.workspace = Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>;
    let deliverer = Arc::new(RecordingDeliverer::new());
    let coord = seed_coord(&deps, graph.project).await;
    let service = OverlapService::new(
        deps.clone(),
        Arc::clone(&deliverer) as Arc<dyn MessageDeliverer>,
    );
    Fixture {
        service,
        tasks: TaskService::new(deps.clone()),
        workspace,
        deliverer,
        deps,
        project: graph.project,
        coord,
    }
}

async fn seed_coord(deps: &kas_app::Deps, project: kas_domain::ProjectId) -> AgentId {
    let agent = make_agent(deps, project, "coord", "lead", AgentKind::Coordinator, None);
    deps.agents.save(&agent).await.expect("save coord");
    agent.id()
}

pub(crate) fn make_agent(
    deps: &kas_app::Deps,
    project: kas_domain::ProjectId,
    name: &str,
    role: &str,
    kind: AgentKind,
    workspace: Option<AgentWorkspace>,
) -> Agent {
    let mut agent = Agent::new(
        AgentId::from_uuid(deps.ids.next_uuid()),
        project,
        AgentName::new(name).expect("name"),
        RoleName::new(role).expect("role"),
        kind,
        kas_app::testing::sample_model(),
        PermissionMode::Manual,
    );
    if let Some(space) = workspace {
        agent.set_workspace(space);
    }
    agent
}

pub(crate) async fn seed_worker(fx: &Fixture, name: &str, cwd: &str) -> Agent {
    let loaded = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("missing project");
    let repo = loaded.primary_repo().expect("repo").id();
    seed_worktree(fx, name, cwd, repo, Vec::new()).await
}

pub(crate) async fn seed_inplace(fx: &Fixture, name: &str) -> Agent {
    let agent = make_agent(
        &fx.deps,
        fx.project,
        name,
        "core",
        AgentKind::Worker,
        Some(AgentWorkspace::InPlace {
            cwd: PathBuf::from("/p"),
        }),
    );
    fx.deps.agents.save(&agent).await.expect("save");
    agent
}

pub(crate) fn spec_with(files: &[&str]) -> TaskSpec {
    TaskSpec {
        files: files.iter().copied().map(str::to_owned).collect(),
        ..TaskSpec::default()
    }
}

pub(crate) async fn started_task(
    fx: &Fixture,
    title: &str,
    files: &[&str],
    agent: AgentId,
) -> Task {
    let created = fx
        .tasks
        .create(
            fx.project,
            TaskTitle::new(title).expect("title"),
            spec_with(files),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create");
    fx.tasks
        .assign(ProjectScope::Owner, created.id(), Some(agent))
        .await
        .expect("assign");
    fx.tasks
        .apply(ProjectScope::Owner, created.id(), TaskCommand::Start)
        .await
        .expect("start")
}

pub(crate) async fn inplace_pair(fx: &Fixture, path: &str) {
    let left = seed_inplace(fx, "ann").await;
    let right = seed_inplace(fx, "bob").await;
    started_task(fx, "Alpha", &[path], left.id()).await;
    started_task(fx, "Beta", &[path], right.id()).await;
}

pub(crate) fn set_live(fx: &Fixture, worktree: &str, paths: &[&str]) {
    fx.workspace.set_changed_paths(
        PathBuf::from(worktree),
        paths.iter().copied().map(str::to_owned).collect(),
    );
}

pub(crate) async fn live_pair(fx: &Fixture, paths: &[&str]) -> (Agent, Agent) {
    let left = seed_worker(fx, "ann", "/wt-a").await;
    let right = seed_worker(fx, "bob", "/wt-b").await;
    set_live(fx, "/wt-a", paths);
    set_live(fx, "/wt-b", paths);
    started_task(fx, "Alpha", &[], left.id()).await;
    started_task(fx, "Beta", &[], right.id()).await;
    (left, right)
}

pub(crate) async fn add_second_repo(fx: &Fixture) -> (RepoId, RepoId) {
    attach_backend_and_frontend(&fx.deps, fx.project, "overlap-front", "develop").await
}

pub(crate) async fn seed_two_checkout_worker(
    fx: &Fixture,
    name: &str,
    cwd: &str,
    other: &str,
) -> Agent {
    let loaded = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("missing");
    let backend = loaded.repo_by_name("backend").expect("backend").id();
    let frontend = loaded.repo_by_name("frontend").expect("frontend").id();
    seed_worktree(
        fx,
        name,
        cwd,
        backend,
        vec![RepoCheckout {
            repo: frontend,
            path: PathBuf::from(other),
        }],
    )
    .await
}

async fn seed_worktree(
    fx: &Fixture,
    name: &str,
    cwd: &str,
    repo: RepoId,
    others: Vec<RepoCheckout>,
) -> Agent {
    let agent = make_agent(
        &fx.deps,
        fx.project,
        name,
        "core",
        AgentKind::Worker,
        Some(AgentWorkspace::Worktree {
            cwd: PathBuf::from(cwd),
            repo,
            others,
            read_only: Vec::new(),
        }),
    );
    fx.deps.agents.save(&agent).await.expect("save");
    agent
}

pub(crate) fn notes(fx: &Fixture) -> Vec<String> {
    fx.deliverer
        .recorded()
        .into_iter()
        .filter(|(id, _)| *id == fx.coord)
        .map(|(_, body)| body)
        .collect()
}

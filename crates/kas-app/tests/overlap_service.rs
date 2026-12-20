//! [`OverlapService`] tests on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/live_graph.rs"]
mod live_graph;

use kas_app::testing::{FakeWorkspace, RecordingDeliverer};
use kas_app::{AppEvent, MessageDeliverer, OverlapService, TaskService};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, PermissionMode, RoleName, Task,
    TaskCommand, TaskSpec, TaskTitle,
};
use live_graph::live_graph;
use std::path::PathBuf;
use std::sync::Arc;

struct Fixture {
    service: Arc<OverlapService>,
    tasks: TaskService,
    workspace: Arc<FakeWorkspace>,
    deliverer: Arc<RecordingDeliverer>,
    deps: kas_app::Deps,
    project: kas_domain::ProjectId,
    coord: AgentId,
}

async fn fixture() -> Fixture {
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

fn make_agent(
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

async fn seed_worker(fx: &Fixture, name: &str, cwd: &str) -> Agent {
    let loaded = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("missing project");
    let repo = loaded.repos().first().expect("repo").id();
    let agent = make_agent(
        &fx.deps,
        fx.project,
        name,
        "core",
        AgentKind::Worker,
        Some(AgentWorkspace::Worktree {
            cwd: PathBuf::from(cwd),
            repo,
        }),
    );
    fx.deps.agents.save(&agent).await.expect("save worker");
    agent
}

async fn seed_inplace(fx: &Fixture, name: &str) -> Agent {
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

fn spec_with(files: &[&str]) -> TaskSpec {
    TaskSpec {
        files: files.iter().copied().map(str::to_owned).collect(),
        ..TaskSpec::default()
    }
}

async fn started_task(fx: &Fixture, title: &str, files: &[&str], agent: AgentId) -> Task {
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
        .assign(kas_app::ProjectScope::Owner, created.id(), Some(agent))
        .await
        .expect("assign");
    fx.tasks
        .apply(
            kas_app::ProjectScope::Owner,
            created.id(),
            TaskCommand::Start,
        )
        .await
        .expect("start")
}

async fn inplace_pair(fx: &Fixture, path: &str) {
    let left = seed_inplace(fx, "ann").await;
    let right = seed_inplace(fx, "bob").await;
    started_task(fx, "Alpha", &[path], left.id()).await;
    started_task(fx, "Beta", &[path], right.id()).await;
}

fn set_live(fx: &Fixture, worktree: &str, paths: &[&str]) {
    fx.workspace.set_changed_paths(
        PathBuf::from(worktree),
        paths.iter().copied().map(str::to_owned).collect(),
    );
}

async fn live_pair(fx: &Fixture, paths: &[&str]) -> (Agent, Agent) {
    let left = seed_worker(fx, "ann", "/wt-a").await;
    let right = seed_worker(fx, "bob", "/wt-b").await;
    set_live(fx, "/wt-a", paths);
    set_live(fx, "/wt-b", paths);
    started_task(fx, "Alpha", &[], left.id()).await;
    started_task(fx, "Beta", &[], right.id()).await;
    (left, right)
}

fn notes(fx: &Fixture) -> Vec<String> {
    fx.deliverer
        .recorded()
        .into_iter()
        .filter(|(id, _)| *id == fx.coord)
        .map(|(_, body)| body)
        .collect()
}

#[tokio::test]
async fn declared_paths_overlap() {
    let fx = fixture().await;
    inplace_pair(&fx, "crates/shared.rs").await;
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["crates/shared.rs".to_owned()]);
}

#[tokio::test]
async fn live_diff_overlap() {
    let fx = fixture().await;
    live_pair(&fx, &["live.rs"]).await;
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["live.rs".to_owned()]);
}

#[tokio::test]
async fn note_not_repeated_for_same_pair() {
    let fx = fixture().await;
    inplace_pair(&fx, "same.rs").await;
    fx.service.check(fx.project).await.expect("check");
    fx.service.check(fx.project).await.expect("check again");
    let recorded = notes(&fx);
    assert_eq!(recorded.len(), 1);
    assert!(recorded[0].contains("Tasks “Alpha” and “Beta” both touch: same.rs"));
    assert!(recorded[0].contains("Consider ordering them or merging the work."));
}

#[tokio::test]
async fn new_path_sends_another_note() {
    let fx = fixture().await;
    live_pair(&fx, &["one.rs"]).await;
    fx.service.check(fx.project).await.expect("check");
    set_live(&fx, "/wt-a", &["one.rs", "two.rs"]);
    set_live(&fx, "/wt-b", &["one.rs", "two.rs"]);
    fx.service.check(fx.project).await.expect("check grown");
    assert_eq!(notes(&fx).len(), 2);
}

#[tokio::test]
async fn git_error_skips_that_task() {
    let fx = fixture().await;
    live_pair(&fx, &["keep.rs"]).await;
    let skipped = seed_worker(&fx, "cam", "/wt-c").await;
    fx.workspace.fail_changed_paths(PathBuf::from("/wt-c"));
    started_task(&fx, "Gamma", &["keep.rs"], skipped.id()).await;
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["keep.rs".to_owned()]);
}

#[tokio::test]
async fn todo_and_done_tasks_are_ignored() {
    let fx = fixture().await;
    let active = seed_inplace(&fx, "ann").await;
    let queued = seed_inplace(&fx, "bob").await;
    let finished = seed_inplace(&fx, "cam").await;
    started_task(&fx, "Alpha", &["x.rs"], active.id()).await;
    let todo = fx
        .tasks
        .create(
            fx.project,
            TaskTitle::new("Todo").expect("title"),
            spec_with(&["x.rs"]),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("todo");
    fx.tasks
        .assign(kas_app::ProjectScope::Owner, todo.id(), Some(queued.id()))
        .await
        .expect("assign");
    let done = started_task(&fx, "Done", &["x.rs"], finished.id()).await;
    fx.tasks
        .apply(
            kas_app::ProjectScope::Owner,
            done.id(),
            TaskCommand::SubmitForReview,
        )
        .await
        .expect("review");
    fx.tasks
        .apply(
            kas_app::ProjectScope::Owner,
            done.id(),
            TaskCommand::Approve,
        )
        .await
        .expect("approve");
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps, Vec::new());
}

#[tokio::test]
async fn check_publishes_when_set_changes() {
    let fx = fixture().await;
    inplace_pair(&fx, "same.rs").await;
    let mut stream = fx.deps.bus.subscribe();
    fx.service.check(fx.project).await.expect("check");
    let event = stream.next().await;
    assert!(matches!(
        event,
        Some(AppEvent::OverlapsChanged { project }) if project == fx.project
    ));
}

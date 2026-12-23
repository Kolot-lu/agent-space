//! [`CheckpointService`] tests on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/live_graph.rs"]
mod live_graph;

pub(crate) use kas_app::testing::{FakeWorkspace, FixedClock};
pub(crate) use kas_app::{
    AppError, Checkpoint, CheckpointList, CheckpointService, CheckpointTarget, Clock, Deps,
    MailboxService, NoopDeliverer, ProjectScope, ReviewService, TaskService,
};
pub(crate) use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, PermissionMode, Repo, RepoId, RepoName,
    RoleName, Task, TaskCommand, TaskStatus,
};
use live_graph::live_graph;
pub(crate) use std::path::PathBuf;
pub(crate) use std::sync::Arc;
pub(crate) use time::{Duration, OffsetDateTime};
pub(crate) use uuid::Uuid;

pub(crate) struct Fixture {
    checkpoints: Arc<CheckpointService>,
    tasks: TaskService,
    workspace: Arc<FakeWorkspace>,
    mailbox: Arc<MailboxService>,
    deps: Deps,
    project: kas_domain::ProjectId,
    clock: Arc<dyn Clock>,
}

pub(crate) async fn fixture() -> Fixture {
    let graph = live_graph("cp-svc").await;
    let workspace = Arc::new(FakeWorkspace::new(PathBuf::from("fake-cp-wt")));
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::UNIX_EPOCH + Duration::days(30),
    ));
    let mut deps = graph.deps.clone();
    deps.workspace = Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>;
    deps.clock = Arc::clone(&clock) as Arc<dyn Clock>;
    let deliverer: Arc<dyn kas_app::MessageDeliverer> = Arc::new(NoopDeliverer);
    let mailbox = Arc::new(MailboxService::new(deps.clone(), deliverer));
    let checkpoints = CheckpointService::new(
        deps.clone(),
        Arc::clone(&graph.agents),
        Arc::clone(&mailbox),
    );
    Fixture {
        checkpoints,
        tasks: TaskService::new(deps.clone()),
        workspace,
        mailbox,
        deps,
        project: graph.project,
        clock: clock as Arc<dyn Clock>,
    }
}

pub(crate) async fn bind_worktree(fx: &Fixture, agent: &mut Agent) {
    let project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let repo = project.repos().first().map_or_else(
        || RepoId::from_uuid(Uuid::from_u128(1)),
        kas_domain::Repo::id,
    );
    agent.set_workspace(AgentWorkspace::Worktree {
        cwd: PathBuf::from("/wt"),
        repo,
        others: Vec::new(),
        read_only: Vec::new(),
    });
    fx.deps.agents.save(agent).await.expect("save");
}

pub(crate) async fn seed_worker(fx: &Fixture, name: &str, worktree: bool) -> Agent {
    let mut agent = Agent::new(
        AgentId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        AgentName::new(name).expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        kas_app::testing::sample_model(),
        PermissionMode::Manual,
    );
    if worktree {
        bind_worktree(fx, &mut agent).await;
    } else {
        agent.set_workspace(AgentWorkspace::InPlace {
            cwd: PathBuf::from("/p"),
        });
        fx.deps.agents.save(&agent).await.expect("save");
    }
    agent
}

pub(crate) async fn new_task(fx: &Fixture, title: &str) -> Task {
    kas_app::testing::create_titled_task(&fx.tasks, fx.project, title).await
}

pub(crate) async fn assign_start(fx: &Fixture, task: Task, agent: AgentId) -> Task {
    kas_app::testing::assign_and_start(&fx.tasks, task, agent).await
}

pub(crate) async fn finish(fx: &Fixture, task: Task) -> Task {
    let task = fx
        .tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::SubmitForReview)
        .await
        .expect("r");
    fx.tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::Approve)
        .await
        .expect("d")
}

pub(crate) fn cp(number: u32, label: &str, created_at: i64) -> Checkpoint {
    Checkpoint {
        number,
        label: label.into(),
        created_at,
        commit: format!("c{number}"),
        head: "h".into(),
        files: 1,
        added: 1,
        removed: 0,
    }
}

pub(crate) fn create_labels(ws: &FakeWorkspace) -> Vec<String> {
    ws.create_checkpoint_calls()
        .into_iter()
        .map(|call| call.2)
        .collect()
}

pub(crate) async fn task_in_review(fx: &Fixture) -> Task {
    let worker = seed_worker(fx, "worker", true).await;
    let started = assign_start(fx, new_task(fx, "T").await, worker.id()).await;
    fx.tasks
        .apply(
            ProjectScope::Owner,
            started.id(),
            TaskCommand::SubmitForReview,
        )
        .await
        .expect("submit")
}

#[path = "checkpoint_service/auto.rs"]
mod auto;
#[path = "checkpoint_service/multi_repo.rs"]
mod multi_repo;
#[path = "checkpoint_service/prune.rs"]
mod prune;
#[path = "checkpoint_service/rollback.rs"]
mod rollback;
#[path = "checkpoint_service/scope.rs"]
mod scope;

//! [`CheckpointService`] tests on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/live_graph.rs"]
mod live_graph;

use kas_app::testing::{FakeWorkspace, FixedClock};
use kas_app::{
    AppError, Checkpoint, CheckpointList, CheckpointService, CheckpointTarget, Clock, Deps,
    MailboxService, NoopDeliverer, ReviewService, TaskService,
};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, PermissionMode, Repo, RepoId, RepoName,
    RoleName, Task, TaskCommand, TaskSpec, TaskStatus, TaskTitle,
};
use live_graph::live_graph;
use std::path::PathBuf;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

struct Fixture {
    checkpoints: Arc<CheckpointService>,
    tasks: TaskService,
    workspace: Arc<FakeWorkspace>,
    mailbox: Arc<MailboxService>,
    deps: Deps,
    project: kas_domain::ProjectId,
    clock: Arc<dyn Clock>,
}

async fn fixture() -> Fixture {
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

async fn bind_worktree(fx: &Fixture, agent: &mut Agent) {
    let project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let repo = project.repos().first().map_or_else(
        || RepoId::from_uuid(Uuid::from_u128(1)),
        kas_domain::Repo::id,
    );
    agent.set_workspace(AgentWorkspace::Worktree {
        cwd: PathBuf::from("/wt"),
        repo,
    });
    fx.deps.agents.save(agent).await.expect("save");
}

async fn seed_worker(fx: &Fixture, name: &str, worktree: bool) -> Agent {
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

async fn new_task(fx: &Fixture, title: &str) -> Task {
    fx.tasks
        .create(
            fx.project,
            TaskTitle::new(title).expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create")
}

async fn assign_start(fx: &Fixture, task: Task, agent: AgentId) -> Task {
    let task = fx.tasks.assign(task.id(), Some(agent)).await.expect("a");
    fx.tasks
        .apply(task.id(), TaskCommand::Start)
        .await
        .expect("s")
}

async fn finish(fx: &Fixture, task: Task) -> Task {
    let task = fx
        .tasks
        .apply(task.id(), TaskCommand::SubmitForReview)
        .await
        .expect("r");
    fx.tasks
        .apply(task.id(), TaskCommand::Approve)
        .await
        .expect("d")
}

fn cp(number: u32, label: &str, created_at: i64) -> Checkpoint {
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

fn create_labels(ws: &FakeWorkspace) -> Vec<String> {
    ws.create_checkpoint_calls()
        .into_iter()
        .map(|call| call.2)
        .collect()
}

async fn task_in_review(fx: &Fixture) -> Task {
    let worker = seed_worker(fx, "worker", true).await;
    let started = assign_start(fx, new_task(fx, "T").await, worker.id()).await;
    fx.tasks
        .apply(started.id(), TaskCommand::SubmitForReview)
        .await
        .expect("submit")
}

#[tokio::test]
async fn auto_checkpoint_labels_on_workflow() {
    let fx = fixture().await;
    let task = task_in_review(&fx).await;
    fx.tasks
        .apply(task.id(), TaskCommand::RequestChanges)
        .await
        .unwrap();
    assert_eq!(
        create_labels(&fx.workspace),
        [
            "Before work started",
            "Submitted for review",
            "Sent back for changes"
        ]
    );
}

#[tokio::test]
async fn complete_from_todo_only_submitted_label() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "solo", true).await;
    let task = fx
        .tasks
        .assign(new_task(&fx, "Quick").await.id(), Some(worker.id()))
        .await
        .unwrap();
    fx.tasks
        .complete(task.id(), "done in one shot".into())
        .await
        .unwrap();
    assert_eq!(create_labels(&fx.workspace), ["Submitted for review"]);
}

#[tokio::test]
async fn send_back_takes_sent_back_checkpoint() {
    let fx = fixture().await;
    let task = task_in_review(&fx).await;
    let prior = create_labels(&fx.workspace).len();
    ReviewService::new(fx.deps.clone(), Arc::clone(&fx.mailbox))
        .send_back(task.id(), "please fix".into())
        .await
        .unwrap();
    let added: Vec<_> = create_labels(&fx.workspace)
        .into_iter()
        .skip(prior)
        .collect();
    assert_eq!(added, ["Sent back for changes"]);
}

#[tokio::test]
async fn failing_auto_checkpoint_does_not_fail_status() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "worker", true).await;
    fx.workspace
        .push_checkpoint(Err(AppError::Runtime("boom".into())));
    let task = assign_start(&fx, new_task(&fx, "T").await, worker.id()).await;
    assert_eq!(*task.status(), TaskStatus::InProgress);
}

#[tokio::test]
async fn inplace_and_no_assignee_validation() {
    let fx = fixture().await;
    let inplace = seed_worker(&fx, "local", false).await;
    let task = new_task(&fx, "T").await;
    assert!(fx.checkpoints.create(task.id(), "x".into()).await.is_err());
    fx.tasks
        .assign(task.id(), Some(inplace.id()))
        .await
        .unwrap();
    assert!(fx.checkpoints.create(task.id(), "x".into()).await.is_err());
    assert!(matches!(
        fx.checkpoints.list(task.id()).await.unwrap().target,
        CheckpointTarget::InPlace
    ));
}

#[tokio::test]
async fn rollback_refuses_done_and_backup_failure_skips_restore() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "worker", true).await;
    let done = finish(
        &fx,
        assign_start(&fx, new_task(&fx, "T").await, worker.id()).await,
    )
    .await;
    assert_eq!(*done.status(), TaskStatus::Done);
    fx.workspace.push_checkpoint_list(Ok(CheckpointList {
        items: vec![cp(1, "old", 1)],
        current: Some(1),
    }));
    assert!(matches!(
        fx.checkpoints.rollback(done.id(), 1).await,
        Err(AppError::Validation(_))
    ));
    let open = assign_start(&fx, new_task(&fx, "Open").await, worker.id()).await;
    fx.workspace.push_checkpoint_list(Ok(CheckpointList {
        items: vec![cp(1, "keep", 1)],
        current: None,
    }));
    fx.workspace
        .push_checkpoint(Err(AppError::Runtime("backup failed".into())));
    assert!(fx.checkpoints.rollback(open.id(), 1).await.is_err());
    assert_eq!(fx.workspace.restore_checkpoint_calls().len(), 0);
}

#[tokio::test]
async fn rollback_takes_backup_and_notes() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "worker", true).await;
    let task = assign_start(&fx, new_task(&fx, "Feature").await, worker.id()).await;
    let _ = fx.workspace.create_checkpoint_calls();
    fx.workspace.push_checkpoint_list(Ok(CheckpointList {
        items: vec![cp(1, "before", 1)],
        current: None,
    }));
    fx.workspace
        .push_checkpoint(Ok(cp(2, "Backup before rolling back to “before”", 2)));
    fx.workspace.push_restore(Ok(()));
    let outcome = fx.checkpoints.rollback(task.id(), 1).await.unwrap();
    assert_eq!(outcome.backup.number, 2);
    assert_eq!(fx.workspace.restore_checkpoint_calls().len(), 1);
    let notes = fx.mailbox.list_by_project(fx.project, 20).await.unwrap();
    assert!(notes.iter().any(|m| m.body().contains("rolled back")));
}

#[tokio::test]
async fn prune_rules() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "w", true).await;
    let missing = "11111111-1111-1111-1111-111111111111";
    let old_done = finish(
        &fx,
        assign_start(&fx, new_task(&fx, "Old").await, worker.id()).await,
    )
    .await;
    let recent_done = finish(
        &fx,
        assign_start(&fx, new_task(&fx, "Recent").await, worker.id()).await,
    )
    .await;
    let open = new_task(&fx, "Open").await;
    let now = fx.clock.now().unix_timestamp();
    fx.workspace.push_checkpoint_tasks(Ok(vec![
        (missing.into(), now - Duration::days(20).whole_seconds()),
        (
            old_done.id().to_string(),
            now - Duration::days(20).whole_seconds(),
        ),
        (
            recent_done.id().to_string(),
            now - Duration::days(2).whole_seconds(),
        ),
        (
            open.id().to_string(),
            now - Duration::days(20).whole_seconds(),
        ),
    ]));
    fx.workspace.push_delete_checkpoints(Ok(2));
    fx.workspace.push_delete_checkpoints(Ok(3));
    assert_eq!(fx.checkpoints.prune().await.unwrap(), 5);
}

#[tokio::test]
async fn prune_continues_after_failing_repo() {
    let fx = fixture().await;
    let mut project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let mut repos = project.repos().to_vec();
    let broken = Repo::new(
        RepoId::from_uuid(Uuid::from_u128(99)),
        fx.project,
        RepoName::new("broken").expect("name"),
        PathBuf::from("/kas-broken-repo"),
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    repos.insert(0, broken);
    project.set_repos(repos).expect("set");
    fx.deps.projects.save(&project).await.expect("save");
    let missing = "22222222-2222-2222-2222-222222222222";
    fx.workspace
        .push_checkpoint_tasks(Err(AppError::Runtime("broken repo".into())));
    fx.workspace
        .push_checkpoint_tasks(Ok(vec![(missing.into(), 1)]));
    fx.workspace.push_delete_checkpoints(Ok(4));
    assert_eq!(fx.checkpoints.prune().await.unwrap(), 4);
}

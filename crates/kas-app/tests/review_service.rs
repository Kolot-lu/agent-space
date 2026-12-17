//! [`ReviewService`] tests on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::{
    FakeConnector, FakeWorkspace, RecordingEventBus, memory_deps, sample_model,
};
use kas_app::{
    AppError, AppResult, ApproveOutcome, BranchReview, Deps, MailboxService, MergeOutcome,
    MessageRepo, NoopDeliverer, ReviewService, ReviewTarget, TaskService,
};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, Message, MessageId, MessageKind,
    PermissionMode, Project, ProjectId, ProjectName, Repo, RepoId, RepoName, RoleName, Sender,
    TaskCommand, TaskSpec, TaskStatus, TaskTitle,
};
use std::path::PathBuf;
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

/// [`MessageRepo`] that always fails on save (forces mailbox send errors).
struct FailingMessageRepo;

#[async_trait::async_trait]
impl MessageRepo for FailingMessageRepo {
    async fn get(&self, _id: MessageId) -> AppResult<Option<Message>> {
        Ok(None)
    }

    async fn save(&self, _message: &Message) -> AppResult<()> {
        Err(AppError::Storage("forced mailbox failure".into()))
    }

    async fn inbox(&self, _agent: AgentId, _unread_only: bool) -> AppResult<Vec<Message>> {
        Ok(Vec::new())
    }

    async fn list_by_project(&self, _project: ProjectId, _limit: usize) -> AppResult<Vec<Message>> {
        Ok(Vec::new())
    }
}

struct Fixture {
    review: Arc<ReviewService>,
    tasks: TaskService,
    workspace: Arc<FakeWorkspace>,
    mailbox: Arc<MailboxService>,
    deps: Deps,
    project: ProjectId,
}

async fn fixture() -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let workspace = Arc::new(FakeWorkspace::new(PathBuf::from("fake-wt")));
    let connector = Arc::new(FakeConnector::new());
    let deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>,
    );
    let project = seed_project(&deps).await;
    let mailbox = Arc::new(MailboxService::new(
        deps.clone(),
        Arc::new(NoopDeliverer) as Arc<dyn kas_app::MessageDeliverer>,
    ));
    let review = ReviewService::new(deps.clone(), Arc::clone(&mailbox));
    Fixture {
        review,
        tasks: TaskService::new(deps.clone()),
        workspace,
        mailbox,
        deps,
        project,
    }
}

async fn seed_project(deps: &Deps) -> ProjectId {
    let id = ProjectId::from_uuid(Uuid::from_u128(1));
    let mut project = Project::new(
        id,
        ProjectName::new("demo").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    let root = std::env::temp_dir().join("kas-review-demo");
    let _ = std::fs::create_dir_all(&root);
    project
        .set_root(std::fs::canonicalize(&root).unwrap_or(root))
        .expect("root");
    let repo_path = project.root().join("app");
    let _ = std::fs::create_dir_all(&repo_path);
    let repo = Repo::new(
        RepoId::from_uuid(Uuid::from_u128(2)),
        id,
        RepoName::new("app").expect("repo"),
        repo_path,
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    project.set_repos(vec![repo]).expect("repos");
    deps.projects.save(&project).await.expect("save project");
    id
}

async fn seed_agent(
    fx: &Fixture,
    name: &str,
    kind: AgentKind,
    workspace: Option<AgentWorkspace>,
) -> Agent {
    let mut agent = Agent::new(
        kas_domain::AgentId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        AgentName::new(name).expect("name"),
        RoleName::new(if kind == AgentKind::Coordinator {
            "coordinator"
        } else {
            "core"
        })
        .expect("role"),
        kind,
        sample_model(),
        PermissionMode::Manual,
    );
    if let Some(ws) = workspace {
        agent.set_workspace(ws);
    }
    fx.deps.agents.save(&agent).await.expect("save agent");
    agent
}

async fn task_in_review(fx: &Fixture, assignee: Option<kas_domain::AgentId>) -> kas_domain::Task {
    let title = TaskTitle::new("Ship feature").expect("title");
    let mut task = fx
        .tasks
        .create(
            fx.project,
            title,
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create");
    if let Some(id) = assignee {
        task = fx.tasks.assign(task.id(), Some(id)).await.expect("assign");
    }
    task = fx
        .tasks
        .apply(task.id(), TaskCommand::Start)
        .await
        .expect("start");
    fx.tasks
        .apply(task.id(), TaskCommand::SubmitForReview)
        .await
        .expect("submit")
}

async fn seed_coord(fx: &Fixture) -> Agent {
    seed_agent(fx, "coordinator", AgentKind::Coordinator, None).await
}

#[tokio::test]
async fn approve_inplace_marks_done() {
    let fx = fixture().await;
    let _coord = seed_coord(&fx).await;
    let worker = seed_agent(
        &fx,
        "worker",
        AgentKind::Worker,
        Some(AgentWorkspace::InPlace {
            cwd: PathBuf::from("/project"),
        }),
    )
    .await;
    let task = task_in_review(&fx, Some(worker.id())).await;
    assert_eq!(
        fx.review.approve(task.id()).await.expect("approve"),
        ApproveOutcome::Done { merge: None }
    );
    assert_eq!(
        *fx.tasks.get(task.id()).await.expect("get").status(),
        TaskStatus::Done
    );
}

fn script_worktree(fx: &Fixture, conflicts: Vec<String>, merge: MergeOutcome) {
    fx.workspace.push_branch_review(Ok(BranchReview {
        branch: "kas/x/worker".into(),
        target: "main".into(),
        commits_ahead: 1,
        files: Vec::new(),
        uncommitted_files: 0,
        conflicts,
    }));
    fx.workspace.push_merge_outcome(Ok(merge));
}

async fn seed_worktree_worker(fx: &Fixture) -> Agent {
    seed_agent(
        fx,
        "worker",
        AgentKind::Worker,
        Some(AgentWorkspace::Worktree {
            cwd: PathBuf::from("/wt"),
            repo: RepoId::from_uuid(Uuid::from_u128(2)),
        }),
    )
    .await
}

async fn review_task_with_merge(fx: &Fixture, commit: &str) -> kas_domain::Task {
    let _coord = seed_coord(fx).await;
    let worker = seed_worktree_worker(fx).await;
    script_worktree(
        fx,
        Vec::new(),
        MergeOutcome::Merged {
            commit: commit.to_owned(),
        },
    );
    task_in_review(fx, Some(worker.id())).await
}

fn review_with_failing_mailbox(deps: Deps) -> Arc<ReviewService> {
    let mut broken = deps;
    broken.messages = Arc::new(FailingMessageRepo);
    let deliverer: Arc<dyn kas_app::MessageDeliverer> = Arc::new(NoopDeliverer);
    ReviewService::new(
        broken.clone(),
        Arc::new(MailboxService::new(broken, deliverer)),
    )
}

#[tokio::test]
async fn approve_worktree_merge_done() {
    let fx = fixture().await;
    let commit = "abcdef0123456789";
    let task = review_task_with_merge(&fx, commit).await;
    assert_eq!(
        fx.review.approve(task.id()).await.expect("approve"),
        ApproveOutcome::Done {
            merge: Some(commit.into())
        }
    );
    assert_eq!(
        *fx.tasks.get(task.id()).await.unwrap().status(),
        TaskStatus::Done
    );
}

#[tokio::test]
async fn approve_succeeds_when_mailbox_note_fails() {
    let fx = fixture().await;
    let commit = "deadbeef01234567";
    let task = review_task_with_merge(&fx, commit).await;
    let review = review_with_failing_mailbox(fx.deps.clone());
    assert_eq!(
        review.approve(task.id()).await.expect("approve"),
        ApproveOutcome::Done {
            merge: Some(commit.into())
        }
    );
    assert_eq!(
        *fx.tasks.get(task.id()).await.expect("get").status(),
        TaskStatus::Done
    );
}

#[tokio::test]
async fn approve_conflicts_keeps_review() {
    let fx = fixture().await;
    let worker = seed_worktree_worker(&fx).await;
    script_worktree(
        &fx,
        vec!["a.rs".into()],
        MergeOutcome::Conflicts {
            files: vec!["a.rs".into()],
        },
    );
    let task = task_in_review(&fx, Some(worker.id())).await;
    assert!(matches!(
        fx.review.approve(task.id()).await.unwrap(),
        ApproveOutcome::Conflicts { .. }
    ));
    assert_eq!(
        *fx.tasks.get(task.id()).await.unwrap().status(),
        TaskStatus::Review
    );
}

#[tokio::test]
async fn send_back_validates_and_notifies() {
    let fx = fixture().await;
    let _coord = seed_coord(&fx).await;
    let worker = seed_agent(&fx, "worker", AgentKind::Worker, None).await;
    let task = task_in_review(&fx, Some(worker.id())).await;

    let err = fx
        .review
        .send_back(task.id(), "   ".into())
        .await
        .expect_err("empty");
    assert!(matches!(err, AppError::Validation(_)));

    let updated = fx
        .review
        .send_back(task.id(), "please fix tests".into())
        .await
        .expect("send_back");
    assert_eq!(updated.status(), &TaskStatus::InProgress);

    let inbox = fx.mailbox.inbox(worker.id(), false).await.expect("inbox");
    assert!(
        inbox
            .iter()
            .any(|m| m.body().contains("Changes requested") && m.from() == &Sender::User)
    );
    let coord = fx
        .deps
        .agents
        .list_by_project(fx.project)
        .await
        .expect("list")
        .into_iter()
        .find(|a| a.kind() == AgentKind::Coordinator)
        .expect("coord");
    let coord_inbox = fx.mailbox.inbox(coord.id(), false).await.expect("coord");
    assert!(
        coord_inbox
            .iter()
            .any(|m| m.body().contains("sent back") && m.kind() == MessageKind::Note)
    );
}

#[tokio::test]
async fn approve_wrong_status_is_validation() {
    let fx = fixture().await;
    let task = fx
        .tasks
        .create(
            fx.project,
            TaskTitle::new("Todo").expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create");
    let err = fx.review.approve(task.id()).await.expect_err("todo");
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn get_no_assignee_target() {
    let fx = fixture().await;
    let task = task_in_review(&fx, None).await;
    let review = fx.review.get(task.id()).await.expect("get");
    assert!(matches!(review.target, ReviewTarget::NoAssignee));
}

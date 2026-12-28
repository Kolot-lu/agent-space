//! [`ReviewService`] tests on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

pub(crate) use kas_app::testing::{
    FakeConnector, FakeWorkspace, RecordingEventBus, memory_deps, sample_model,
};
pub(crate) use kas_app::{
    AppError, AppResult, ApproveOutcome, BranchReview, Deps, MailboxService, MergeOutcome,
    MessageRepo, NoopDeliverer, ProjectScope, ReviewService, ReviewTarget, TaskService,
};
pub(crate) use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, Message, MessageId, MessageKind,
    PermissionMode, Project, ProjectId, ProjectName, Repo, RepoId, RepoName, RoleName, Sender,
    TaskCommand, TaskId, TaskSpec, TaskStatus, TaskTitle,
};
use std::path::PathBuf;
use std::sync::Arc;
pub(crate) use time::OffsetDateTime;
pub(crate) use uuid::Uuid;

/// [`MessageRepo`] that always fails on save (forces mailbox send errors).
pub(crate) struct FailingMessageRepo;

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

pub(crate) struct Fixture {
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) review: Arc<ReviewService>,
    pub(crate) tasks: TaskService,
    pub(crate) workspace: Arc<FakeWorkspace>,
    pub(crate) mailbox: Arc<MailboxService>,
    pub(crate) deps: Deps,
    pub(crate) project: ProjectId,
}

pub(crate) async fn assert_approve_done(
    review: &ReviewService,
    fx: &Fixture,
    task: TaskId,
    merge: Option<&str>,
) {
    let outcome = review
        .approve(ProjectScope::Owner, task)
        .await
        .expect("approve");
    assert!(
        matches!(outcome, ApproveOutcome::Done { .. }),
        "unexpected approve outcome: {outcome:?}"
    );
    let ApproveOutcome::Done { merges } = outcome else {
        return;
    };
    match merge {
        None => assert!(
            merges.is_empty() || merges.iter().all(|item| item.commit.is_none()),
            "expected no merge commit, got {merges:?}"
        ),
        Some(commit) => {
            assert_eq!(merges.len(), 1);
            assert_eq!(merges[0].commit.as_deref(), Some(commit));
        }
    }
    assert_eq!(
        *fx.tasks
            .get(ProjectScope::Owner, task)
            .await
            .expect("get")
            .status(),
        TaskStatus::Done
    );
}

pub(crate) async fn fixture() -> Fixture {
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
        bus,
        review,
        tasks: TaskService::new(deps.clone()),
        workspace,
        mailbox,
        deps,
        project,
    }
}

pub(crate) async fn seed_project(deps: &Deps) -> ProjectId {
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

pub(crate) async fn seed_agent(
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

pub(crate) async fn task_in_review(
    fx: &Fixture,
    assignee: Option<kas_domain::AgentId>,
) -> kas_domain::Task {
    task_in_review_titled(fx, "Ship feature", assignee).await
}

pub(crate) async fn task_in_review_titled(
    fx: &Fixture,
    title: &str,
    assignee: Option<kas_domain::AgentId>,
) -> kas_domain::Task {
    let mut task = kas_app::testing::create_titled_task(&fx.tasks, fx.project, title).await;
    if let Some(id) = assignee {
        task = fx
            .tasks
            .assign(ProjectScope::Owner, task.id(), Some(id))
            .await
            .expect("assign");
    }
    task = fx
        .tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .expect("start");
    fx.tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::SubmitForReview)
        .await
        .expect("submit")
}

pub(crate) async fn seed_coord(fx: &Fixture) -> Agent {
    seed_agent(fx, "coordinator", AgentKind::Coordinator, None).await
}

pub(crate) fn script_worktree(fx: &Fixture, conflicts: Vec<String>, merge: MergeOutcome) {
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

pub(crate) async fn seed_worktree_worker(fx: &Fixture) -> Agent {
    seed_agent(
        fx,
        "worker",
        AgentKind::Worker,
        Some(AgentWorkspace::Worktree {
            cwd: PathBuf::from("/wt"),
            repo: RepoId::from_uuid(Uuid::from_u128(2)),
            others: Vec::new(),
            read_only: Vec::new(),
        }),
    )
    .await
}

pub(crate) async fn review_task_with_merge(fx: &Fixture, commit: &str) -> kas_domain::Task {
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

pub(crate) fn review_with_failing_mailbox(deps: Deps) -> Arc<ReviewService> {
    let mut broken = deps;
    broken.messages = Arc::new(FailingMessageRepo);
    let deliverer: Arc<dyn kas_app::MessageDeliverer> = Arc::new(NoopDeliverer);
    ReviewService::new(
        broken.clone(),
        Arc::new(MailboxService::new(broken, deliverer)),
    )
}

#[path = "review_service/approve.rs"]
mod approve;
#[path = "review_service/cancel.rs"]
mod cancel;
#[path = "review_service/corrections.rs"]
mod corrections;
#[path = "review_service/decide.rs"]
mod decide;
#[path = "review_service/edit.rs"]
mod edit;
#[path = "review_service/forge/mod.rs"]
mod forge;
#[path = "review_service/get.rs"]
mod get;
#[path = "review_service/hand_in.rs"]
mod hand_in;
#[path = "review_service/held.rs"]
mod held;
#[path = "review_service/merge_queue/mod.rs"]
mod merge_queue;
#[path = "review_service/multi_repo.rs"]
mod multi_repo;
#[path = "review_service/scope.rs"]
mod scope;
#[path = "review_service/send_back.rs"]
mod send_back;

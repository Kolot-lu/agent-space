//! Report and feed suites plus [`ReportService`] on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{CompletionGate, FeedRepo, GateFailure, ReportRepo};
use kas_app::testing::suites::{feed_repo, report_repo};
use kas_app::testing::{
    FakeCompletionGate, InMemoryFeedRepo, InMemoryProjectRepo, InMemoryReportRepo,
    InMemoryTaskRepo, RecordingDeliverer, RecordingEventBus, monogram_new_project,
    rejecting_memory_deps, sample_model, write_bare_git_dir,
};
use kas_app::{
    AppError, CompleteArgs, Deps, MailboxService, MessageDeliverer, ProjectService, ReportService,
    TaskService,
};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, DaemonCheck, MemoryRecordId, MessageKind, PermissionMode,
    ProjectId, ReportOutcome, RoleName, TaskCommand, TaskId, TaskSpec, TaskStatus, TaskTitle,
};
use std::sync::Arc;
use uuid::Uuid;

#[tokio::test]
async fn report_and_feed_suites_on_fakes() {
    let projects = InMemoryProjectRepo::new();
    let tasks = InMemoryTaskRepo::new();
    report_repo::run(&projects, &tasks, &InMemoryReportRepo::new()).await;
    feed_repo::run(&projects, &InMemoryFeedRepo::new()).await;
}

struct Fx {
    deps: Deps,
    reports: Arc<InMemoryReportRepo>,
    feed: Arc<InMemoryFeedRepo>,
    mailbox: Arc<MailboxService>,
    service: ReportService,
    tasks: TaskService,
    project: ProjectId,
    worker: AgentId,
    coordinator: Option<AgentId>,
    _git: tempfile::TempDir,
}

async fn fixture(with_coordinator: bool) -> Fx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let deps = rejecting_memory_deps(Arc::new(RecordingEventBus::new()));
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(monogram_new_project(
            "FeedReports",
            git.path().to_path_buf(),
        ))
        .await
        .expect("project");
    let coordinator = if with_coordinator {
        Some(save_agent(&deps, project.id(), "lead", AgentKind::Coordinator).await)
    } else {
        None
    };
    let worker = save_agent(&deps, project.id(), "hand", AgentKind::Worker).await;
    let deliverer: Arc<dyn MessageDeliverer> = Arc::new(RecordingDeliverer::new());
    let mailbox = Arc::new(MailboxService::new(deps.clone(), deliverer));
    let reports = Arc::new(InMemoryReportRepo::new());
    let feed = Arc::new(InMemoryFeedRepo::new());
    let tasks = TaskService::new(deps.clone());
    let service = ReportService::new(
        deps.clone(),
        Arc::clone(&reports) as Arc<dyn ReportRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        Arc::clone(&mailbox),
        tasks.clone(),
    );
    Fx {
        deps,
        reports,
        feed,
        mailbox,
        service,
        tasks,
        project: project.id(),
        worker,
        coordinator,
        _git: git,
    }
}

async fn save_agent(deps: &Deps, project: ProjectId, name: &str, kind: AgentKind) -> AgentId {
    let id = AgentId::from_uuid(deps.ids.next_uuid());
    let agent = Agent::new(
        id,
        project,
        AgentName::new(name).expect("name"),
        RoleName::new("core").expect("role"),
        kind,
        sample_model(),
        PermissionMode::Manual,
    );
    deps.agents.save(&agent).await.expect("agent");
    id
}

async fn assigned_started(fx: &Fx) -> kas_domain::TaskId {
    let title = TaskTitle::new("report work").expect("title");
    let role = RoleName::new("core").expect("role");
    let created = fx
        .tasks
        .create(fx.project, title, TaskSpec::default(), role)
        .await
        .expect("task");
    let assigned = fx
        .tasks
        .assign(created.id(), Some(fx.worker))
        .await
        .expect("assign");
    fx.tasks
        .apply(assigned.id(), TaskCommand::Start)
        .await
        .expect("start")
        .id()
}

fn args(summary: &str, blockers: Option<&str>) -> CompleteArgs {
    CompleteArgs {
        summary: summary.into(),
        files_changed: vec!["app/src/lib.rs".into()],
        learnings: vec!["assert feed rows".into()],
        blockers: blockers.map(str::to_owned),
    }
}

#[tokio::test]
async fn complete_saves_report_feed_and_handoff() {
    let fx = fixture(true).await;
    let task_id = assigned_started(&fx).await;
    let (task, report) = fx
        .service
        .complete_task(fx.worker, args("done", None))
        .await
        .expect("complete");
    assert_eq!(task.status(), &TaskStatus::Review);
    assert_eq!(task.id(), task_id);
    assert_eq!(report.outcome(), ReportOutcome::Completed);
    assert_eq!(fx.reports.list_by_task(task_id).await.unwrap().len(), 1);
    assert_eq!(fx.feed.list(fx.project, None, 10).await.unwrap().len(), 1);
    let inbox = fx
        .mailbox
        .inbox(fx.coordinator.expect("coord"), false)
        .await
        .expect("inbox");
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].kind(), MessageKind::Handoff);
    assert_eq!(inbox[0].subject(), "task-report");
    assert!(inbox[0].body().contains("done"));
}

#[tokio::test]
async fn invalid_complete_leaves_task_in_progress() {
    let fx = fixture(true).await;
    let task_id = assigned_started(&fx).await;
    let err = fx
        .service
        .complete_task(fx.worker, args("   ", None))
        .await
        .expect_err("invalid");
    assert!(matches!(err, AppError::Domain(_)));
    assert_left_in_progress(&fx, task_id).await;
}

#[tokio::test]
async fn blockers_make_blocked_report() {
    let fx = fixture(true).await;
    assigned_started(&fx).await;
    let (_, report) = fx
        .service
        .complete_task(fx.worker, args("stuck", Some("need api")))
        .await
        .expect("complete");
    assert_eq!(report.outcome(), ReportOutcome::Blocked);
    assert_eq!(report.blockers(), Some("need api"));
}

#[tokio::test]
async fn gate_failure_saves_nothing() {
    let mut fx = fixture(true).await;
    let task_id = assigned_started(&fx).await;
    let gate = FakeCompletionGate::fail(vec![GateFailure {
        detail: "missing test run".into(),
        check: DaemonCheck::TestsPass,
        title: "suite is green".into(),
        rule: MemoryRecordId::from_uuid(Uuid::from_u128(91)),
    }]);
    fx.service = ReportService::new(
        fx.deps.clone(),
        Arc::clone(&fx.reports) as Arc<dyn ReportRepo>,
        Arc::clone(&fx.feed) as Arc<dyn FeedRepo>,
        Arc::clone(&fx.mailbox),
        TaskService::new(fx.deps.clone()).with_gate(Arc::new(gate) as Arc<dyn CompletionGate>),
    );
    let err = fx
        .service
        .complete_task(fx.worker, args("done", None))
        .await
        .expect_err("gated");
    assert!(matches!(err, AppError::Validation(_)));
    assert_left_in_progress(&fx, task_id).await;
}

async fn assert_left_in_progress(fx: &Fx, task_id: TaskId) {
    let saved = fx
        .reports
        .list_by_project(fx.project, 10)
        .await
        .unwrap()
        .len();
    assert_eq!(saved, 0);
    let still = fx.tasks.get(task_id).await.expect("task");
    assert_eq!(still.status(), &TaskStatus::InProgress);
}

#[tokio::test]
async fn missing_assignment_and_idle_failure_save_nothing() {
    let fx = fixture(true).await;
    let missing = fx
        .service
        .complete_task(fx.worker, args("done", None))
        .await
        .expect_err("missing");
    assert!(matches!(missing, AppError::NotFound { entity: "task", .. }));
    let idle = fx
        .service
        .agent_failed(fx.worker, "boom".into(), true)
        .await
        .expect("fail");
    assert!(idle.is_none());
    let leftover = fx.reports.list_by_project(fx.project, 8).await.unwrap();
    assert_eq!(leftover.len(), 0);
}

#[tokio::test]
async fn agent_failed_in_progress_keeps_task_status() {
    let fx = fixture(true).await;
    let task_id = assigned_started(&fx).await;
    let report = fx
        .service
        .agent_failed(fx.worker, "boom".into(), false)
        .await
        .expect("fail")
        .expect("report");
    assert_eq!(report.outcome(), ReportOutcome::Failed);
    let unchanged = fx.tasks.get(task_id).await.expect("task");
    assert_eq!(unchanged.status(), &TaskStatus::InProgress);
    assert_eq!(unchanged.id(), task_id);
}

#[tokio::test]
async fn no_coordinator_saves_report_and_feed_only() {
    let fx = fixture(false).await;
    assigned_started(&fx).await;
    fx.service
        .complete_task(fx.worker, args("done", None))
        .await
        .expect("complete");
    assert_eq!(
        fx.reports
            .list_by_project(fx.project, 10)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(fx.feed.list(fx.project, None, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn post_status_enforces_length() {
    let fx = fixture(true).await;
    let author = fx.coordinator.expect("coord");
    fx.service
        .post_status(fx.project, author, "task one done, tests green".into())
        .await
        .expect("post");
    let empty = fx
        .service
        .post_status(fx.project, author, String::new())
        .await;
    assert!(empty.is_err());
    let long = fx
        .service
        .post_status(fx.project, author, "x".repeat(501))
        .await;
    assert!(long.is_err());
}

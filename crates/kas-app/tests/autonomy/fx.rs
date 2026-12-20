//! Shared fixture for autonomy service tests.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::ports::{AutonomyRepo, FeedRepo, ReportRepo};
use kas_app::testing::{
    FixedClock, InMemoryAutonomyRepo, InMemoryFeedRepo, InMemoryReportRepo, RecordingDeliverer,
    RecordingEventBus, assign_and_start, create_titled_task, monogram_new_project,
    rejecting_memory_deps, save_named_agent, write_bare_git_dir,
};
use kas_app::{
    AppEvent, AutonomyService, AutonomySnapshot, Clock, Deps, MailboxService, MessageDeliverer,
    ProjectService, ReportService, ReviewService, TaskService,
};
use kas_domain::{
    AgentId, AgentKind, AutonomyState, AutonomyStopReason, FeedKind, NewReport, ProjectId,
    ReportOutcome, TaskId,
};
use std::sync::Arc;
use time::OffsetDateTime;

pub(crate) struct Fx {
    pub(crate) deps: Deps,
    pub(crate) clock: Arc<FixedClock>,
    pub(crate) feed: Arc<InMemoryFeedRepo>,
    pub(crate) notes: Arc<RecordingDeliverer>,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) autonomy: Arc<AutonomyService>,
    pub(crate) reports: ReportService,
    pub(crate) review: Arc<ReviewService>,
    pub(crate) tasks: TaskService,
    pub(crate) mailbox: Arc<MailboxService>,
    pub(crate) project: ProjectId,
    pub(crate) worker: AgentId,
    pub(crate) coordinator: AgentId,
    pub(crate) _git: tempfile::TempDir,
}

pub(crate) async fn fixture() -> Fx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let bus = Arc::new(RecordingEventBus::new());
    let mut deps = rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn kas_app::EventBus>);
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    deps.clock = Arc::clone(&clock) as Arc<dyn Clock>;
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(monogram_new_project("Autonomy", git.path().to_path_buf()))
        .await
        .expect("project");
    let coordinator = save_named_agent(&deps, project.id(), "lead", AgentKind::Coordinator).await;
    let worker = save_named_agent(&deps, project.id(), "hand", AgentKind::Worker).await;
    let notes = Arc::new(RecordingDeliverer::new());
    let mailbox = Arc::new(MailboxService::new(
        deps.clone(),
        Arc::clone(&notes) as Arc<dyn MessageDeliverer>,
    ));
    let feed = Arc::new(InMemoryFeedRepo::new());
    let autonomy = AutonomyService::new(
        deps.clone(),
        Arc::new(InMemoryAutonomyRepo::new()) as Arc<dyn AutonomyRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        Arc::clone(&notes) as Arc<dyn MessageDeliverer>,
    );
    let tasks = TaskService::new(deps.clone());
    let reports = ReportService::new(
        deps.clone(),
        Arc::new(InMemoryReportRepo::new()) as Arc<dyn ReportRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        Arc::clone(&mailbox),
        tasks.clone(),
    );
    reports.bind_autonomy(Arc::clone(&autonomy));
    let review =
        ReviewService::new(deps.clone(), Arc::clone(&mailbox)).with_autonomy(Arc::clone(&autonomy));
    Fx {
        deps,
        clock,
        feed,
        notes,
        bus,
        autonomy,
        reports,
        review,
        tasks,
        mailbox,
        project: project.id(),
        worker,
        coordinator,
        _git: git,
    }
}

pub(crate) async fn started_task(fx: &Fx, title: &str) -> TaskId {
    let created = create_titled_task(&fx.tasks, fx.project, title).await;
    assign_and_start(&fx.tasks, created, fx.worker).await.id()
}

fn report(fx: &Fx, task: TaskId, outcome: ReportOutcome, summary: &str) -> NewReport {
    NewReport {
        project: fx.project,
        agent: fx.worker,
        task: Some(task),
        outcome,
        summary: summary.into(),
        files_changed: Vec::new(),
        learnings: Vec::new(),
        blockers: None,
    }
}

pub(crate) fn failed_report(fx: &Fx, task: TaskId) -> NewReport {
    report(fx, task, ReportOutcome::Failed, "boom")
}

pub(crate) fn completed_report(fx: &Fx, task: TaskId) -> NewReport {
    report(fx, task, ReportOutcome::Completed, "done")
}

pub(crate) async fn submit_failed(fx: &Fx, task: TaskId) {
    fx.reports
        .submit(failed_report(fx, task))
        .await
        .expect("fail");
}

pub(crate) async fn submit_completed(fx: &Fx, task: TaskId) {
    fx.reports
        .submit(completed_report(fx, task))
        .await
        .expect("done report");
}

pub(crate) async fn snapshot(fx: &Fx) -> AutonomySnapshot {
    fx.autonomy.get(fx.project).await.expect("get")
}

pub(crate) async fn assert_running(fx: &Fx) {
    assert!(snapshot(fx).await.state.is_running());
}

pub(crate) async fn assert_stopped(fx: &Fx, check: impl FnOnce(&AutonomyStopReason) -> bool) {
    match snapshot(fx).await.state {
        AutonomyState::Stopped { reason, .. } => assert!(check(&reason), "{reason:?}"),
        running @ AutonomyState::Running { .. } => {
            panic!("expected stopped, got {running:?}")
        }
    }
}

pub(crate) async fn assert_stop_once(fx: &Fx) {
    assert_eq!(feed_autonomy(fx).await.len(), 1);
    assert_eq!(autonomy_events(fx), 1);
    assert_eq!(stop_notes(fx).len(), 1);
}

pub(crate) async fn feed_autonomy(fx: &Fx) -> Vec<String> {
    fx.feed
        .list(fx.project, None, 50)
        .await
        .expect("feed")
        .into_iter()
        .filter(|entry| matches!(entry.kind(), FeedKind::Autonomy))
        .map(|entry| entry.text().to_owned())
        .collect()
}

pub(crate) fn autonomy_events(fx: &Fx) -> usize {
    fx.bus
        .published()
        .into_iter()
        .filter(|event| matches!(event, AppEvent::AutonomyChanged { .. }))
        .count()
}

pub(crate) fn stop_notes(fx: &Fx) -> Vec<String> {
    fx.notes
        .recorded()
        .into_iter()
        .filter(|(id, body)| *id == fx.coordinator && body.contains("autonomy stopped"))
        .map(|(_, body)| body)
        .collect()
}

//! [`TaskService::complete`] runs the completion gate before any status change.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{CompletionGate, GateFailure};
use kas_app::testing::{FakeCompletionGate, RecordingEventBus, rejecting_memory_deps};
use kas_app::testing::{monogram_new_project, write_bare_git_dir};
use kas_app::{AppError, ProjectService, TaskService};
use kas_domain::{
    DaemonCheck, MemoryRecordId, RoleName, TaskCommand, TaskSpec, TaskStatus, TaskTitle,
};
use std::sync::Arc;
use uuid::Uuid;

async fn started_task() -> (TaskService, kas_domain::TaskId) {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = rejecting_memory_deps(bus);
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project("Gate", git.path().to_path_buf()))
        .await
        .expect("project");
    let tasks = TaskService::new(deps);
    let task = tasks
        .create(
            project.id(),
            TaskTitle::new("Ship").expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("task");
    tasks
        .apply(kas_app::ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .expect("start");
    (tasks, task.id())
}

fn failure(title: &str, check: DaemonCheck, detail: &str) -> GateFailure {
    GateFailure {
        rule: MemoryRecordId::from_uuid(Uuid::from_u128(11)),
        title: title.into(),
        check,
        detail: detail.into(),
    }
}

fn gated_with(
    tasks: TaskService,
    gate: FakeCompletionGate,
) -> (TaskService, Arc<FakeCompletionGate>) {
    let gate = Arc::new(gate);
    (
        tasks.with_gate(Arc::clone(&gate) as Arc<dyn CompletionGate>),
        gate,
    )
}

#[tokio::test]
async fn failing_gate_returns_validation_lines_and_leaves_the_task() {
    let (tasks, id) = started_task().await;
    let (gated, gate) = gated_with(
        tasks,
        FakeCompletionGate::fail(vec![
            failure(
                "Stay inside owned paths",
                DaemonCheck::OwnedPathsOnly,
                "src/x.rs",
            ),
            failure(
                "Tests must pass",
                DaemonCheck::TestsPass,
                "no test run through run_command since the task started",
            ),
        ]),
    );
    let err = gated
        .complete(kas_app::ProjectScope::Owner, id, "ready".into())
        .await
        .expect_err("gated");
    assert!(
        matches!(
            &err,
            AppError::Validation(text)
                if text
                    == "rule \"Stay inside owned paths\" (owned_paths_only): src/x.rs\nrule \"Tests must pass\" (tests_pass): no test run through run_command since the task started"
        ),
        "{err:?}"
    );
    let saved = gated
        .get(kas_app::ProjectScope::Owner, id)
        .await
        .expect("task");
    assert_eq!(saved.status(), &TaskStatus::InProgress);
    assert_eq!(saved.summary(), None);
    assert_eq!(gate.calls(), 1);
}

#[tokio::test]
async fn passing_gate_completes_like_an_ungated_service() {
    let (tasks, id) = started_task().await;
    let (gated, _) = gated_with(tasks, FakeCompletionGate::pass());
    let done = gated
        .complete(kas_app::ProjectScope::Owner, id, "ready for review".into())
        .await
        .expect("complete");
    assert_eq!(done.status(), &TaskStatus::Review);
    assert_eq!(done.summary(), Some("ready for review"));
}

#[tokio::test]
async fn apply_is_not_gated() {
    let (tasks, id) = started_task().await;
    let (gated, _) = gated_with(
        tasks,
        FakeCompletionGate::fail(vec![failure(
            "Stay inside owned paths",
            DaemonCheck::OwnedPathsOnly,
            "src/x.rs",
        )]),
    );
    let blocked = gated
        .apply(kas_app::ProjectScope::Owner, id, TaskCommand::Block)
        .await
        .expect("apply");
    assert!(matches!(blocked.status(), TaskStatus::Blocked { .. }));
}

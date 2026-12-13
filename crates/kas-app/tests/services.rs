//! Unit tests for [`ProjectService`] and [`TaskService`] on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::{
    RecordingEventBus, RejectingConnector, RejectingWorkspace, memory_deps, write_bare_git_dir,
};
use kas_app::{AppError, AppEvent, Deps, ProjectService, TaskService};
use kas_domain::{
    AgentId, ProjectId, ProjectName, RoleName, TaskCommand, TaskSpec, TaskStatus, TaskTitle,
};
use std::sync::Arc;
use uuid::Uuid;

fn test_deps(bus: Arc<RecordingEventBus>) -> Deps {
    memory_deps(
        bus,
        Arc::new(RejectingConnector),
        Arc::new(RejectingWorkspace),
    )
}

fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "develop");
    dir
}

#[tokio::test]
async fn create_project_on_git_dir_and_reject_non_git() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let projects = ProjectService::new(deps);
    let git = make_git_dir();
    let created = projects
        .create(ProjectName::new("Demo").unwrap(), git.path().to_path_buf())
        .await
        .expect("create");
    assert_eq!(created.name().as_str(), "Demo");
    assert_eq!(created.repos().len(), 1);
    assert_eq!(created.repos()[0].name().as_str(), "main");
    assert_eq!(created.repos()[0].default_branch(), "develop");
    assert!(matches!(
        bus.published().as_slice(),
        [AppEvent::ProjectSaved { .. }]
    ));

    let plain = tempfile::tempdir().expect("plain");
    let err = projects
        .create(
            ProjectName::new("Nope").unwrap(),
            plain.path().to_path_buf(),
        )
        .await
        .expect_err("non-git");
    assert!(matches!(err, AppError::Runtime(_)));
}

#[tokio::test]
async fn task_create_assign_apply_complete() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let projects = ProjectService::new(deps.clone());
    let tasks = TaskService::new(deps);
    let git = make_git_dir();
    let project = projects
        .create(ProjectName::new("Demo").unwrap(), git.path().to_path_buf())
        .await
        .unwrap();

    let task = tasks
        .create(
            project.id(),
            TaskTitle::new("Implement feature").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(task.status(), &TaskStatus::Todo);

    let agent = AgentId::from_uuid(Uuid::from_u128(99));
    let with_agent = tasks.assign(task.id(), Some(agent)).await.unwrap();
    assert_eq!(with_agent.assignee(), Some(agent));

    let started = tasks.apply(task.id(), TaskCommand::Start).await.unwrap();
    assert_eq!(started.status(), &TaskStatus::InProgress);

    let reviewed = tasks
        .complete(task.id(), "ready for review".into())
        .await
        .unwrap();
    assert_eq!(reviewed.status(), &TaskStatus::Review);
    assert_eq!(reviewed.summary(), Some("ready for review"));

    let saved_tasks = bus
        .published()
        .into_iter()
        .filter(|event| matches!(event, AppEvent::TaskSaved { .. }))
        .count();
    assert_eq!(saved_tasks, 4);
}

#[tokio::test]
async fn create_task_missing_project_is_not_found() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(bus);
    let tasks = TaskService::new(deps);
    let missing = ProjectId::from_uuid(Uuid::from_u128(7));
    let err = tasks
        .create(
            missing,
            TaskTitle::new("Orphan").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
        .await
        .expect_err("missing project");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}

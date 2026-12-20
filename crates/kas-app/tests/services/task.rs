use super::*;
use std::sync::Arc;

#[tokio::test]
async fn task_create_assign_apply_complete() {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(Arc::clone(&bus));
    let projects = ProjectService::new(deps.clone());
    let tasks = TaskService::new(deps.clone());
    let git = make_git_dir();
    let project = projects
        .create(new_project("Demo", git.path().to_path_buf()))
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
    let row = kas_domain::Agent::new(
        agent,
        project.id(),
        kas_domain::AgentName::new("worker").unwrap(),
        RoleName::new("core").unwrap(),
        kas_domain::AgentKind::Worker,
        kas_app::testing::sample_model(),
        kas_domain::PermissionMode::Manual,
    );
    deps.agents.save(&row).await.unwrap();
    let with_agent = tasks
        .assign(kas_app::ProjectScope::Owner, task.id(), Some(agent))
        .await
        .unwrap();
    assert_eq!(with_agent.assignee(), Some(agent));

    let started = tasks
        .apply(kas_app::ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .unwrap();
    assert_eq!(started.status(), &TaskStatus::InProgress);

    let reviewed = tasks
        .complete(
            kas_app::ProjectScope::Owner,
            task.id(),
            "ready for review".into(),
        )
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

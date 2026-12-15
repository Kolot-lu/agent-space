//! [`ProjectRepo::delete_data`] removes one project's related rows in one transaction.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AgentRepo, EventLog, MessageRepo, PermissionRepo, ProjectRepo, TaskRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{
    Agent, AgentEventKind, AgentId, AgentKind, AgentName, Message, MessageId, MessageKind,
    ModelChoice, ModelId, PermissionMode, PermissionOption, PermissionOptionKind,
    PermissionRequest, PermissionRequestId, Project, ProjectId, ProjectName, ProviderId, Recipient,
    RoleName, Sender, Task, TaskId, TaskSpec, TaskTitle,
};
use kas_store::Store;
use time::OffsetDateTime;
use uuid::Uuid;

#[tokio::test]
async fn delete_data_removes_only_that_projects_rows() {
    let store = Store::open_in_memory().expect("store");
    let (project_a, agent_a) = seed_project(&store, 1, "Alpha").await;
    let (project_b, agent_b) = seed_project(&store, 2, "Beta").await;

    store
        .projects()
        .delete_data(project_a)
        .await
        .expect("delete_data");

    assert_purged(&store, project_a, agent_a).await;
    assert_kept(&store, project_b, agent_b).await;

    let missing = store
        .projects()
        .delete_data(project_a)
        .await
        .expect_err("second delete");
    assert!(matches!(
        missing,
        kas_app::AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}

async fn seed_project(store: &Store, n: u128, name: &str) -> (ProjectId, AgentId) {
    let project = ProjectId::from_uuid(Uuid::from_u128(n));
    let agent = AgentId::from_uuid(Uuid::from_u128(n + 10));
    let mut entity = Project::new(
        project,
        ProjectName::new(name).expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity
        .set_root(abs_path(format!("project-{n}")))
        .expect("root");
    store.projects().save(&entity).await.expect("project");
    store
        .agents()
        .save(&sample_agent(agent, project, &format!("worker-{n}")))
        .await
        .expect("agent");
    store
        .tasks()
        .save(&sample_task(n + 20, project, name))
        .await
        .expect("task");
    store
        .messages()
        .save(&sample_message(n + 30, project, agent))
        .await
        .expect("message");
    store
        .permissions()
        .save(&sample_permission(n + 40, agent))
        .await
        .expect("permission");
    store
        .event_log()
        .append(
            agent,
            OffsetDateTime::UNIX_EPOCH,
            AgentEventKind::AssistantText { text: name.into() },
        )
        .await
        .expect("event");
    (project, agent)
}

async fn assert_purged(store: &Store, project: ProjectId, agent: AgentId) {
    assert!(matches!(store.projects().get(project).await, Ok(None)));
    assert_eq!(
        store.agents().list_by_project(project).await.expect("a"),
        Vec::new()
    );
    assert_eq!(
        store.tasks().list_by_project(project).await.expect("a"),
        Vec::new()
    );
    assert_eq!(
        store
            .messages()
            .list_by_project(project, 10)
            .await
            .expect("a"),
        Vec::new()
    );
    assert_eq!(
        store.event_log().tail(agent, 0, 10).await.expect("a"),
        Vec::new()
    );
    assert_eq!(
        store.permissions().list_pending(&[agent]).await.expect("a"),
        Vec::new()
    );
}

async fn assert_kept(store: &Store, project: ProjectId, agent: AgentId) {
    assert!(matches!(store.projects().get(project).await, Ok(Some(_))));
    assert_eq!(
        store
            .agents()
            .list_by_project(project)
            .await
            .expect("b")
            .len(),
        1
    );
    assert_eq!(
        store
            .tasks()
            .list_by_project(project)
            .await
            .expect("b")
            .len(),
        1
    );
    assert_eq!(
        store
            .messages()
            .list_by_project(project, 10)
            .await
            .expect("b")
            .len(),
        1
    );
    assert_eq!(
        store.event_log().tail(agent, 0, 10).await.expect("b").len(),
        1
    );
    assert_eq!(
        store
            .permissions()
            .list_pending(&[agent])
            .await
            .expect("b")
            .len(),
        1
    );
}

fn sample_agent(id: AgentId, project: ProjectId, name: &str) -> Agent {
    Agent::new(
        id,
        project,
        AgentName::new(name).expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        ModelChoice {
            provider: ProviderId::new("claude").expect("provider"),
            model: ModelId::new("opus").expect("model"),
            reasoning_effort: None,
        },
        PermissionMode::Manual,
    )
}

fn sample_task(n: u128, project: ProjectId, title: &str) -> Task {
    Task::new(
        TaskId::from_uuid(Uuid::from_u128(n)),
        project,
        TaskTitle::new(title).expect("title"),
        TaskSpec::default(),
        RoleName::new("core").expect("role"),
    )
}

fn sample_message(n: u128, project: ProjectId, agent: AgentId) -> Message {
    Message::new(
        MessageId::from_uuid(Uuid::from_u128(n)),
        project,
        Sender::User,
        Recipient::Agent { id: agent },
        MessageKind::Note,
        "subject".into(),
        "body".into(),
        None,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("message")
}

fn sample_permission(n: u128, agent: AgentId) -> PermissionRequest {
    PermissionRequest::new(
        PermissionRequestId::from_uuid(Uuid::from_u128(n)),
        agent,
        "Edit".into(),
        "write".into(),
        vec![PermissionOption {
            id: "allow".into(),
            label: "Allow".into(),
            kind: PermissionOptionKind::AllowOnce,
        }],
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("permission")
}

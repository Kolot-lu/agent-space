//! Tests for [`CoordinatorService::remove_project`].

use super::*;
use kas_domain::{
    AgentEventKind, AgentId, IsolationMode, Message, MessageId, MessageKind, PermissionOption,
    PermissionOptionKind, PermissionRequest, PermissionRequestId, Recipient, RoleName, Sender,
    Task, TaskId, TaskSpec, TaskTitle,
};
use time::OffsetDateTime;
use uuid::Uuid;

async fn seed_related_rows(fx: &Fixture, project: &Project, agent_id: AgentId) {
    let seed = agent_id.as_uuid().as_u128();
    let task = Task::new(
        TaskId::from_uuid(Uuid::from_u128(seed.wrapping_add(1))),
        project.id(),
        TaskTitle::new("cleanup").expect("title"),
        TaskSpec::default(),
        RoleName::new("core").expect("role"),
    );
    fx.deps.tasks.save(&task).await.expect("task");
    let message = Message::new(
        MessageId::from_uuid(Uuid::from_u128(seed.wrapping_add(2))),
        project.id(),
        Sender::User,
        Recipient::Agent { id: agent_id },
        MessageKind::Note,
        "note".into(),
        "body".into(),
        None,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("message");
    fx.deps.messages.save(&message).await.expect("message");
    let options = [PermissionOption {
        id: "allow".into(),
        label: "Allow".into(),
        kind: PermissionOptionKind::AllowOnce,
    }];
    fx.deps
        .permissions
        .save(
            &PermissionRequest::new(
                PermissionRequestId::from_uuid(Uuid::from_u128(seed.wrapping_add(3))),
                agent_id,
                "tool".into(),
                "desc".into(),
                options.to_vec(),
                OffsetDateTime::UNIX_EPOCH,
            )
            .expect("permission"),
        )
        .await
        .expect("perm");
    fx.deps
        .event_log
        .append(
            agent_id,
            OffsetDateTime::UNIX_EPOCH,
            AgentEventKind::AssistantText { text: "hi".into() },
        )
        .await
        .expect("event");
}

async fn assert_project_purged(fx: &Fixture, project: kas_domain::ProjectId, agent: AgentId) {
    assert!(matches!(fx.deps.projects.get(project).await, Ok(None)));
    assert_eq!(
        fx.deps
            .agents
            .list_by_project(project)
            .await
            .expect("agents"),
        Vec::new()
    );
    assert_eq!(
        fx.deps.tasks.list_by_project(project).await.expect("tasks"),
        Vec::new()
    );
    assert_eq!(
        fx.deps
            .messages
            .list_by_project(project, 50)
            .await
            .expect("messages"),
        Vec::new()
    );
    assert_eq!(
        fx.deps.event_log.tail(agent, 0, 10).await.expect("events"),
        Vec::new()
    );
}

async fn assert_project_kept(fx: &Fixture, project: kas_domain::ProjectId, agent: AgentId) {
    assert!(matches!(fx.deps.projects.get(project).await, Ok(Some(_))));
    assert_eq!(
        fx.deps
            .agents
            .list_by_project(project)
            .await
            .expect("agents")
            .len(),
        1
    );
    assert_eq!(
        fx.deps
            .tasks
            .list_by_project(project)
            .await
            .expect("tasks")
            .len(),
        1
    );
    assert_eq!(
        fx.deps
            .messages
            .list_by_project(project, 50)
            .await
            .expect("messages")
            .len(),
        1
    );
    assert_eq!(
        fx.deps
            .event_log
            .tail(agent, 0, 10)
            .await
            .expect("events")
            .len(),
        1
    );
}

async fn make_worktrees_project(fx: &Fixture, name: &str) -> (tempfile::TempDir, Project) {
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    mark_bare_git_committed(git.path(), "main");
    let projects = ProjectService::new(fx.deps.clone());
    let project = projects
        .create(kas_app::NewProject {
            name: ProjectName::new(name).expect("name"),
            root: git.path().to_path_buf(),
            description: None,
            icon: kas_domain::ProjectIcon::Monogram,
        })
        .await
        .expect("create");
    projects
        .set_isolation(project.id(), IsolationMode::Worktrees)
        .await
        .expect("worktrees");
    (git, project)
}

#[tokio::test]
async fn remove_project_stops_agent_purges_rows_and_publishes_once() {
    let fx = fixture("fake-default").await;
    let (_git_a, project_a) = make_project(&fx, "alpha").await;
    let (_git_b, project_b) = make_project(&fx, "beta").await;
    let agent_a = fx
        .coordinator
        .ensure_started(project_a.id(), PermissionMode::Manual)
        .await
        .expect("start a");
    let agent_b = fx
        .coordinator
        .ensure_started(project_b.id(), PermissionMode::Manual)
        .await
        .expect("start b");
    seed_related_rows(&fx, &project_a, agent_a.id()).await;
    seed_related_rows(&fx, &project_b, agent_b.id()).await;

    fx.coordinator
        .remove_project(project_a.id())
        .await
        .expect("remove");

    assert!(
        fx.connector
            .session(agent_a.id())
            .expect("session a")
            .record()
            .closed
    );
    assert_project_purged(&fx, project_a.id(), agent_a.id()).await;
    assert_project_kept(&fx, project_b.id(), agent_b.id()).await;

    let deleted = fx
        .bus
        .published()
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                AppEvent::ProjectDeleted { id } if *id == project_a.id()
            )
        })
        .count();
    assert_eq!(deleted, 1);

    let err = fx
        .coordinator
        .remove_project(project_a.id())
        .await
        .expect_err("second remove");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}

#[tokio::test]
async fn remove_project_holds_lock_against_concurrent_send() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_worktrees_project(&fx, "locked").await;
    fx.coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("coordinator");
    let release = fx.workspace.block_next_remove();

    let coordinator_remove = Arc::clone(&fx.coordinator);
    let project_id = project.id();
    let remove_handle =
        tokio::spawn(async move { coordinator_remove.remove_project(project_id).await });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    let coordinator_send = Arc::clone(&fx.coordinator);
    let send_handle = tokio::spawn(async move {
        coordinator_send
            .send(project_id, "hello".into(), None)
            .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(
        !send_handle.is_finished(),
        "send must wait on the project lock held by remove"
    );

    drop(release);
    remove_handle
        .await
        .expect("join remove")
        .expect("remove ok");
    let send_err = send_handle.await.expect("join send").expect_err("send");
    assert!(matches!(
        send_err,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
    assert_eq!(
        fx.deps
            .agents
            .list_by_project(project.id())
            .await
            .expect("agents"),
        Vec::new()
    );
}

#[tokio::test]
async fn remove_project_keeps_dirty_worktree_path() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_worktrees_project(&fx, "dirty").await;
    fx.coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("start");
    fx.workspace.keep_next_remove_dirty();
    fx.coordinator
        .remove_project(project.id())
        .await
        .expect("remove");
    assert_eq!(fx.workspace.removed().len(), 1);
}

#[tokio::test]
async fn remove_project_also_clears_the_worktree_of_a_removed_agent() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_worktrees_project(&fx, "past").await;
    let worker = fx
        .agents
        .spawn(
            project.id(),
            kas_domain::AgentName::new("worker").expect("name"),
            RoleName::new("core").expect("role"),
            AgentKind::Worker,
            model("fake-default"),
            PermissionMode::Manual,
        )
        .await
        .expect("spawn");
    fx.agents
        .stop(kas_app::ProjectScope::Owner, worker.id())
        .await
        .expect("stop");
    fx.agents
        .remove(kas_app::ProjectScope::Owner, worker.id(), true)
        .await
        .expect("remove agent");
    assert_eq!(fx.workspace.removed().len(), 0);

    fx.coordinator
        .remove_project(project.id())
        .await
        .expect("remove project");

    let cwd = worker.workspace().expect("workspace").cwd().to_path_buf();
    assert_eq!(fx.workspace.removed(), [cwd]);
}

#[tokio::test]
async fn remove_project_continues_when_worktree_remove_fails() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_worktrees_project(&fx, "stuck").await;
    fx.coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("start");
    fx.workspace.fail_next_remove();
    fx.coordinator
        .remove_project(project.id())
        .await
        .expect("remove");
    assert!(matches!(fx.deps.projects.get(project.id()).await, Ok(None)));
    assert_eq!(fx.workspace.removed().len(), 1);
}

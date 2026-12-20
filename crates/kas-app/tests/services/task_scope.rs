use super::same_missing::assert_same_missing;
use super::*;
use kas_app::ProjectScope;
use kas_app::testing::sample_worker;
use kas_domain::{ProjectId, TaskId};

async fn save_worker(deps: &Deps, project: ProjectId, name: &str, n: u128) -> AgentId {
    let id = AgentId::from_uuid(Uuid::from_u128(n));
    deps.agents
        .save(&sample_worker(id, project, name))
        .await
        .unwrap();
    id
}

struct Pair {
    _git_a: tempfile::TempDir,
    _git_b: tempfile::TempDir,
    deps: Deps,
    tasks: TaskService,
    scope: ProjectScope,
    own: AgentId,
    foreign_agent: AgentId,
    own_task: kas_domain::Task,
    foreign_task: kas_domain::Task,
}

async fn pair() -> Pair {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = test_deps(bus);
    let git_a = make_git_dir();
    let git_b = make_git_dir();
    let projects = ProjectService::new(deps.clone());
    let tasks = TaskService::new(deps.clone());
    let project_a = projects
        .create(new_project("A", git_a.path().to_path_buf()))
        .await
        .unwrap();
    let project_b = projects
        .create(new_project("B", git_b.path().to_path_buf()))
        .await
        .unwrap();
    let own = save_worker(&deps, project_a.id(), "own", 11).await;
    let foreign_agent = save_worker(&deps, project_b.id(), "foreign", 12).await;
    let own_task = tasks
        .create(
            project_a.id(),
            TaskTitle::new("Own").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
        .await
        .unwrap();
    let foreign_task = tasks
        .create(
            project_b.id(),
            TaskTitle::new("Foreign").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
        .await
        .unwrap();
    Pair {
        _git_a: git_a,
        _git_b: git_b,
        deps,
        tasks,
        scope: ProjectScope::Project(project_a.id()),
        own,
        foreign_agent,
        own_task,
        foreign_task,
    }
}

#[tokio::test]
async fn task_get_assign_apply_complete_hide_foreign_task() {
    let fx = pair().await;
    let missing = TaskId::from_uuid(Uuid::from_u128(0x99));
    let foreign = fx.foreign_task.id().to_string();
    let missing_id = missing.to_string();
    let same = |err_f: AppError, err_m: AppError| {
        assert_same_missing(&err_f, &err_m, &foreign, &missing_id);
    };
    same(
        fx.tasks
            .get(fx.scope, fx.foreign_task.id())
            .await
            .unwrap_err(),
        fx.tasks.get(fx.scope, missing).await.unwrap_err(),
    );
    same(
        fx.tasks
            .assign(fx.scope, fx.foreign_task.id(), Some(fx.own))
            .await
            .unwrap_err(),
        fx.tasks
            .assign(fx.scope, missing, Some(fx.own))
            .await
            .unwrap_err(),
    );
    same(
        fx.tasks
            .apply(fx.scope, fx.foreign_task.id(), TaskCommand::Start)
            .await
            .unwrap_err(),
        fx.tasks
            .apply(fx.scope, missing, TaskCommand::Start)
            .await
            .unwrap_err(),
    );
    same(
        fx.tasks
            .complete(fx.scope, fx.foreign_task.id(), "done".into())
            .await
            .unwrap_err(),
        fx.tasks
            .complete(fx.scope, missing, "done".into())
            .await
            .unwrap_err(),
    );
    let stored = fx
        .deps
        .tasks
        .get(fx.foreign_task.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.status(), &TaskStatus::Todo);
    assert_eq!(stored.assignee(), None);
}

#[tokio::test]
async fn assign_hides_foreign_assignee_as_missing() {
    let fx = pair().await;
    let missing = AgentId::from_uuid(Uuid::from_u128(0x98));
    let err_f = fx
        .tasks
        .assign(fx.scope, fx.own_task.id(), Some(fx.foreign_agent))
        .await
        .unwrap_err();
    let err_m = fx
        .tasks
        .assign(fx.scope, fx.own_task.id(), Some(missing))
        .await
        .unwrap_err();
    assert_same_missing(
        &err_f,
        &err_m,
        &fx.foreign_agent.to_string(),
        &missing.to_string(),
    );
    let stored = fx.deps.tasks.get(fx.own_task.id()).await.unwrap().unwrap();
    assert_eq!(stored.assignee(), None);
}

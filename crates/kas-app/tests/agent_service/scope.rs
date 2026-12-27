use super::same_missing::assert_same_missing;
use super::*;
use kas_app::testing::{
    FakeCommandRunner, FakeProgressParsers, FakeSettingsRepo, FakeSystemMonitor, manual_governor,
};
use kas_app::{AppError, CommandDeps, CommandLimits, CommandService, NoopDeliverer, ProjectScope};
use kas_domain::AgentId;
use uuid::Uuid;

async fn scoped_workers() -> (
    Fixture,
    tempfile::TempDir,
    tempfile::TempDir,
    AgentService,
    Agent,
    Agent,
) {
    let fx = fixture();
    let (git_a, git_b, service, own, foreign) = two_workers(&fx).await;
    (fx, git_a, git_b, service, own, foreign)
}

fn missing_agent() -> AgentId {
    AgentId::from_uuid(Uuid::from_u128(0x99))
}

async fn spawn_named(service: &AgentService, project: kas_domain::ProjectId, name: &str) -> Agent {
    let worker_name = AgentName::new(name).expect("name");
    let core = RoleName::new("core").expect("role");
    service
        .spawn(
            project,
            worker_name,
            core,
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .expect("spawn")
}

async fn two_workers(
    fx: &Fixture,
) -> (
    tempfile::TempDir,
    tempfile::TempDir,
    AgentService,
    kas_domain::Agent,
    kas_domain::Agent,
) {
    let (git_a, project_a) = create_project(fx).await.unwrap();
    let (git_b, project_b) = create_project(fx).await.unwrap();
    let service = agents(fx);
    let own = spawn_named(&service, project_a.id(), "own").await;
    let foreign = spawn_named(&service, project_b.id(), "foreign").await;
    (git_a, git_b, service, own, foreign)
}

fn commands(fx: &Fixture) -> Arc<CommandService> {
    let settings: Arc<dyn kas_app::ports::SettingsRepo> = Arc::new(FakeSettingsRepo::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_admitting_load();
    let deps = CommandDeps {
        runner: Arc::new(FakeCommandRunner::new()) as _,
        monitor: monitor as _,
        parsers: Arc::new(FakeProgressParsers::new()) as _,
        clock: Arc::clone(&fx.deps.clock),
        ids: Arc::clone(&fx.deps.ids),
        bus: Arc::clone(&fx.deps.bus),
        deliverer: Arc::new(NoopDeliverer) as _,
        agents: Arc::clone(&fx.deps.agents),
        projects: Arc::clone(&fx.deps.projects),
        settings: Arc::clone(&settings),
        storage: None,
        run_logs: None,
        output_bytes: None,
        journal: None,
        history: None,
    };
    CommandService::new(
        deps,
        manual_governor(Arc::clone(&settings), CommandLimits::default()),
    )
}

fn hide_pair(foreign: &Agent, missing: AgentId, err_f: &AppError, err_m: &AppError) {
    assert_same_missing(
        err_f,
        err_m,
        &foreign.id().to_string(),
        &missing.to_string(),
    );
}

#[tokio::test]
async fn agent_lifecycle_hides_foreign_ids_as_missing() {
    let (fx, _git_a, _git_b, service, own, foreign) = scoped_workers().await;
    let missing = missing_agent();
    let scope = ProjectScope::Project(own.project_id());
    let before = fx.deps.agents.get(foreign.id()).await.unwrap().unwrap();
    let err_f = service.get(scope, foreign.id()).await.unwrap_err();
    let err_m = service.get(scope, missing).await.unwrap_err();
    hide_pair(&foreign, missing, &err_f, &err_m);
    let err_f = service.pause(scope, foreign.id()).await.unwrap_err();
    let err_m = service.pause(scope, missing).await.unwrap_err();
    hide_pair(&foreign, missing, &err_f, &err_m);
    let err_f = service.resume(scope, foreign.id()).await.unwrap_err();
    let err_m = service.resume(scope, missing).await.unwrap_err();
    hide_pair(&foreign, missing, &err_f, &err_m);
    let err_f = service.stop(scope, foreign.id()).await.unwrap_err();
    let err_m = service.stop(scope, missing).await.unwrap_err();
    hide_pair(&foreign, missing, &err_f, &err_m);
    let after = fx.deps.agents.get(foreign.id()).await.unwrap().unwrap();
    assert_eq!(after.status(), before.status());
}

#[tokio::test]
async fn agent_input_mode_and_activity_hide_foreign_ids_as_missing() {
    let (fx, _git_a, _git_b, service, own, foreign) = scoped_workers().await;
    let missing = missing_agent();
    let scope = ProjectScope::Project(own.project_id());
    let commands = commands(&fx);
    let err_f = service
        .send_input(scope, foreign.id(), "hi".into())
        .await
        .unwrap_err();
    let err_m = service
        .send_input(scope, missing, "hi".into())
        .await
        .unwrap_err();
    hide_pair(&foreign, missing, &err_f, &err_m);
    let err_f = service
        .set_permission_mode(scope, foreign.id(), PermissionMode::Auto)
        .await
        .unwrap_err();
    let err_m = service
        .set_permission_mode(scope, missing, PermissionMode::Auto)
        .await
        .unwrap_err();
    hide_pair(&foreign, missing, &err_f, &err_m);
    let err_f = service
        .activity(scope, foreign.id(), commands.as_ref())
        .await
        .unwrap_err();
    let err_m = service
        .activity(scope, missing, commands.as_ref())
        .await
        .unwrap_err();
    hide_pair(&foreign, missing, &err_f, &err_m);
    let after = fx.deps.agents.get(foreign.id()).await.unwrap().unwrap();
    assert_eq!(after.permission_mode(), PermissionMode::Manual);
}

#[tokio::test]
async fn answer_permission_hides_foreign_request_as_missing() {
    let (fx, _git_a, _git_b, service, own, foreign) = scoped_workers().await;
    service
        .send_input(ProjectScope::Owner, foreign.id(), "need tool".into())
        .await
        .unwrap();
    let request_id = fx
        .connector
        .session(foreign.id())
        .unwrap()
        .request_permission(PermissionPrompt {
            tool_title: "Bash".into(),
            description: "run ls".into(),
            options: allow_options(),
            mcp_server: None,
            paths: Vec::new(),
        })
        .await
        .unwrap();
    let missing = PermissionRequestId::from_uuid(Uuid::from_u128(0x99));
    let scope = ProjectScope::Project(own.project_id());
    let err_f = service
        .answer_permission(scope, request_id, "allow".into(), Answerer::User)
        .await
        .unwrap_err();
    let err_m = service
        .answer_permission(scope, missing, "allow".into(), Answerer::User)
        .await
        .unwrap_err();
    assert_same_missing(
        &err_f,
        &err_m,
        &request_id.to_string(),
        &missing.to_string(),
    );
    let stored = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
    assert!(matches!(stored.status(), PermissionStatus::Pending));
}

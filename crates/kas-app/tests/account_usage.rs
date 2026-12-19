//! `AgentEventSink` stores account usage and publishes a change event.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::AccountUsageRepo;
use kas_app::testing::{
    FakeConnector, FakeWorkspace, RecordingEventBus, memory_deps_with_mcp, sample_account_usage,
    sample_model, write_bare_git_dir,
};
use kas_app::{
    AgentService, AppError, AppEvent, AppResult, Deps, MailboxService, NewProject, ProjectService,
};
use kas_domain::{
    AccountUsage, AgentKind, AgentName, PermissionMode, ProjectIcon, ProjectName, RoleName,
};
use std::sync::Arc;

struct FailingUsageRepo;

#[async_trait::async_trait]
impl AccountUsageRepo for FailingUsageRepo {
    async fn save(&self, _usage: &AccountUsage) -> AppResult<()> {
        Err(AppError::Storage("account usage write failed".into()))
    }

    async fn list(&self) -> AppResult<Vec<AccountUsage>> {
        Ok(Vec::new())
    }
}

fn git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "main");
    dir
}

async fn spawn_with(
    connector: Arc<FakeConnector>,
    deps_tune: impl FnOnce(&mut Deps),
) -> (Deps, Arc<RecordingEventBus>) {
    let bus = Arc::new(RecordingEventBus::new());
    let workspace_root = std::env::temp_dir().join("kas-app-account-usage-wt");
    let mut deps = memory_deps_with_mcp(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        connector as Arc<dyn kas_app::ports::AgentConnector>,
        Arc::new(FakeWorkspace::new(workspace_root)),
        Arc::new(kas_app::testing::FakeMcpAccess::new()),
    );
    deps_tune(&mut deps);
    let git = git_dir();
    let project = ProjectService::new(deps.clone())
        .create(NewProject {
            name: ProjectName::new("Demo").expect("name"),
            root: git.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .expect("project");
    let mailbox = Arc::new(MailboxService::new(
        deps.clone(),
        Arc::new(kas_app::testing::RecordingDeliverer::new()),
    ));
    AgentService::new(deps.clone(), mailbox)
        .spawn(
            project.id(),
            AgentName::new("worker").expect("agent"),
            RoleName::new("core").expect("role"),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .expect("spawn");
    (deps, bus)
}

#[tokio::test]
async fn agent_event_sink_saves_and_publishes() {
    let usage = sample_account_usage();
    let connector = Arc::new(FakeConnector::new());
    connector.emit_account_usage_on_start(usage.clone());
    let (deps, bus) = spawn_with(connector, |_| {}).await;
    assert_eq!(deps.account_usage.list().await.expect("list"), vec![usage]);
    assert!(
        bus.published()
            .iter()
            .any(|event| matches!(event, AppEvent::AccountUsageChanged { .. }))
    );
}

#[tokio::test]
async fn agent_event_sink_repo_failure_does_not_panic() {
    let connector = Arc::new(FakeConnector::new());
    connector.emit_account_usage_on_start(sample_account_usage());
    let (deps, _) = spawn_with(connector, |deps| {
        deps.account_usage = Arc::new(FailingUsageRepo);
    })
    .await;
    assert_eq!(deps.account_usage.list().await.expect("list").len(), 0);
}

//! `DataService` retention and restore refusals on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::{
    FakeBackupStore, FakeSettingsRepo, InMemoryAgentRepo, InMemoryProjectRepo, sample_model,
};
use kas_app::{
    AgentRepo, AppError, BackupInfo, BackupReason, DataService, KEEP_DAILY_MAX, ProjectRepo,
};
use kas_domain::test_support::abs_path;
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, AgentStatus, IsolationMode, PermissionMode,
    Project, ProjectId, ProjectName, RoleName,
};
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

fn service(
    backups: Arc<FakeBackupStore>,
    settings: Arc<FakeSettingsRepo>,
    projects: Arc<InMemoryProjectRepo>,
    agents: Arc<InMemoryAgentRepo>,
) -> Arc<DataService> {
    DataService::new(backups, settings, projects, agents, 9)
}

#[tokio::test]
async fn retention_keeps_manual_cap() {
    let backups = Arc::new(FakeBackupStore::new("/data"));
    let settings = Arc::new(FakeSettingsRepo::new());
    let data = service(
        Arc::clone(&backups),
        settings,
        Arc::new(InMemoryProjectRepo::new()),
        Arc::new(InMemoryAgentRepo::new()),
    );
    for _ in 0..25 {
        data.create().await.expect("manual");
    }
    let list = data.list().await.expect("list");
    let manuals = list
        .items
        .iter()
        .filter(|i| i.reason == BackupReason::Manual)
        .count();
    assert_eq!(manuals, 20);
}

#[tokio::test]
async fn run_daily_skips_when_newest_under_24h() {
    let backups = Arc::new(FakeBackupStore::new("/data"));
    let data = service(
        Arc::clone(&backups),
        Arc::new(FakeSettingsRepo::new()),
        Arc::new(InMemoryProjectRepo::new()),
        Arc::new(InMemoryAgentRepo::new()),
    );
    let first = data.run_daily().await.expect("first").expect("created");
    let second = data.run_daily().await.expect("second");
    assert!(second.is_none());
    assert_eq!(first.reason, BackupReason::Daily);
}

#[tokio::test]
async fn restore_refusals() {
    let backups = Arc::new(FakeBackupStore::new("/data"));
    let projects = Arc::new(InMemoryProjectRepo::new());
    let agents = Arc::new(InMemoryAgentRepo::new());
    let data = service(
        Arc::clone(&backups),
        Arc::new(FakeSettingsRepo::new()),
        Arc::clone(&projects),
        Arc::clone(&agents),
    );
    let err = data.restore("missing.db".into()).await.expect_err("nf");
    assert!(matches!(err, AppError::NotFound { .. }));

    backups.insert(BackupInfo {
        name: "kas-20200101-000000-manual-v99.db".into(),
        reason: BackupReason::Manual,
        created_at: 1,
        size_bytes: 1,
        schema_version: 99,
        compatible: false,
    });
    let err = data
        .restore("kas-20200101-000000-manual-v99.db".into())
        .await
        .expect_err("newer");
    assert!(matches!(err, AppError::Validation(msg) if msg.contains("newer")));

    backups.insert(BackupInfo {
        name: "kas-20200101-000000-manual-v9.db".into(),
        reason: BackupReason::Manual,
        created_at: 2,
        size_bytes: 1,
        schema_version: 9,
        compatible: true,
    });
    let project_id = ProjectId::from_uuid(Uuid::from_u128(1));
    let mut project = Project::new(
        project_id,
        ProjectName::new("P").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    project
        .set_root(abs_path("data-svc-project"))
        .expect("root");
    project.set_isolation(IsolationMode::InPlace);
    projects.save(&project).await.expect("project");

    let mut agent = Agent::new(
        AgentId::from_uuid(Uuid::from_u128(2)),
        project_id,
        AgentName::new("a").expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    agent.apply(AgentCommand::Start).expect("start");
    agent.apply(AgentCommand::SessionReady).expect("ready");
    agent.apply(AgentCommand::TurnStarted).expect("run");
    assert_eq!(agent.status(), &AgentStatus::Running);
    agents.save(&agent).await.expect("agent");

    let err = data
        .restore("kas-20200101-000000-manual-v9.db".into())
        .await
        .expect_err("busy");
    assert!(matches!(err, AppError::Validation(msg) if msg.contains("pause")));
}

#[tokio::test]
async fn keep_daily_bounds() {
    let data = service(
        Arc::new(FakeBackupStore::new("/data")),
        Arc::new(FakeSettingsRepo::new()),
        Arc::new(InMemoryProjectRepo::new()),
        Arc::new(InMemoryAgentRepo::new()),
    );
    let err = data.set_keep_daily(0).await.expect_err("low");
    assert!(matches!(err, AppError::Validation(_)));
    let err = data
        .set_keep_daily(KEEP_DAILY_MAX + 1)
        .await
        .expect_err("high");
    assert!(matches!(err, AppError::Validation(_)));
    assert_eq!(data.set_keep_daily(7).await.expect("ok"), 7);
}

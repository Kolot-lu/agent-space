use super::*;
use kas_app::testing::{
    FakeSettingsRepo, FakeStorageScanner, FixedClock, InMemoryStorageMarks, manual_governor,
    scanned,
};
use kas_app::{CommandLimits, ScanSnapshot, StorageDeps, StorageService};
use kas_domain::{AgentWorkspace, Repo, RepoId, RepoName, StorageClass, StorageItemKind};
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

pub(super) struct StorageFx {
    pub(super) storage: Arc<StorageService>,
    pub(super) scanner: Arc<FakeStorageScanner>,
}

pub(super) fn bind_storage(fx: &Fixture, service: &AgentService) -> StorageFx {
    let scanner = Arc::new(FakeStorageScanner::new());
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    let marks = Arc::new(InMemoryStorageMarks::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let governor = manual_governor(
        Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        CommandLimits::default(),
    );
    let storage = StorageService::new(StorageDeps {
        projects: Arc::clone(&fx.deps.projects),
        agents: Arc::clone(&fx.deps.agents),
        workspace: Arc::clone(&fx.workspace) as Arc<dyn kas_app::Workspace>,
        scanner: Arc::clone(&scanner) as Arc<dyn kas_app::StorageScanner>,
        marks: marks as Arc<dyn kas_app::StorageMarks>,
        clock: clock as Arc<dyn kas_app::Clock>,
        bus: Arc::clone(&fx.deps.bus),
        governor,
        data_dir: std::env::temp_dir().join("kas-app-agent-workspace-data"),
        deliverer: Arc::clone(&fx.deliverer) as Arc<dyn kas_app::MessageDeliverer>,
    });
    service.bind_storage(Arc::clone(&storage));
    StorageFx { storage, scanner }
}

async fn spawn_in_place(
    fx: &Fixture,
) -> (tempfile::TempDir, kas_domain::Project, AgentService, Agent) {
    let (git, project) = create_project(fx).await.unwrap();
    let (service, agent) = spawn_worker(fx, project.id(), PermissionMode::Manual).await;
    (git, project, service, agent)
}

#[tokio::test]
async fn request_workspace_defaults_to_flagged_primary() {
    let fx = fixture();
    let (_git, project, service, agent) = spawn_in_place(&fx).await;
    let other = tempfile::tempdir().unwrap();
    let mut stored = fx.deps.projects.get(project.id()).await.unwrap().unwrap();
    let flagged = RepoId::from_uuid(Uuid::from_u128(77));
    let extra = Repo::new(
        flagged,
        stored.id(),
        RepoName::new("flagged").unwrap(),
        other.path().to_path_buf(),
        String::from("trunk"),
        None,
        Vec::new(),
    )
    .expect("repo");
    let mut repos = stored.repos().to_vec();
    repos.insert(0, extra);
    stored.set_repos(repos).unwrap();
    stored.set_primary_repo(flagged).unwrap();
    fx.deps.projects.save(&stored).await.unwrap();
    service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap();
    let created = fx.workspace.created();
    assert_eq!(created.len(), 1);
    assert_eq!(
        created[0].2.file_name().and_then(|name| name.to_str()),
        other.path().file_name().and_then(|name| name.to_str())
    );
}

#[tokio::test]
async fn request_workspace_is_idempotent() {
    let fx = fixture();
    let (_git, _project, service, agent) = spawn_in_place(&fx).await;
    let first = service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap();
    let second = service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(fx.workspace.created().len(), 1);
    let saved = agent_row(&service, agent.id()).await;
    assert!(matches!(
        saved.workspace(),
        Some(AgentWorkspace::Worktree { cwd, .. }) if cwd == &first
    ));
}

#[tokio::test]
async fn request_another_repo_adds_checkout() {
    let fx = fixture();
    let (_git, project, service, agent) = spawn_in_place(&fx).await;
    let first = service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap();
    let other = tempfile::tempdir().unwrap();
    let other_id = RepoId::from_uuid(Uuid::from_u128(99));
    let mut stored = fx.deps.projects.get(project.id()).await.unwrap().unwrap();
    let mut repos = stored.repos().to_vec();
    repos.push(
        Repo::new(
            other_id,
            stored.id(),
            RepoName::new("other").unwrap(),
            other.path().to_path_buf(),
            "main".into(),
            None,
            Vec::new(),
        )
        .unwrap(),
    );
    stored.set_repos(repos).unwrap();
    fx.deps.projects.save(&stored).await.unwrap();
    let second = service
        .request_workspace(agent.id(), Some(other_id), None)
        .await
        .unwrap();
    assert_ne!(first, second);
    let saved = agent_row(&service, agent.id()).await;
    let workspace = saved.workspace().unwrap();
    assert_eq!(workspace.cwd(), first.as_path());
    assert_eq!(workspace.checkout_of(other_id), Some(second.as_path()));
    assert_eq!(workspace.checkouts().len(), 2);
}

#[tokio::test]
async fn request_refused_when_disk_paused() {
    let fx = fixture();
    let (_git, _project, service, agent) = spawn_in_place(&fx).await;
    let bound = bind_storage(&fx, &service);
    bound.scanner.set_volume_space(4 << 30, 50 << 30);
    bound.storage.check_disk().await;
    let err = service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("disk space low"));
    assert_eq!(fx.workspace.created().len(), 0);
}

#[tokio::test]
async fn release_returns_in_place_and_keeps_files() {
    let fx = fixture();
    let (_git, project, service, agent) = spawn_in_place(&fx).await;
    let path = service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap();
    assert!(path.exists());
    service.release_workspace(agent.id(), None).await.unwrap();
    let saved = agent_row(&service, agent.id()).await;
    assert!(matches!(
        saved.workspace(),
        Some(AgentWorkspace::InPlace { cwd }) if cwd == project.root()
    ));
    assert!(path.exists(), "release must leave the checkout on disk");
}

#[tokio::test]
async fn released_clean_worktree_classifies_auto() {
    let fx = fixture();
    let (_git, project, service, agent) = spawn_in_place(&fx).await;
    let bound = bind_storage(&fx, &service);
    let path = service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap();
    service.release_workspace(agent.id(), None).await.unwrap();
    let rel = format!(
        "worktrees/worker/{}",
        path.file_name().unwrap().to_string_lossy()
    );
    let mut node = scanned(StorageItemKind::Worktree, &rel, path, 8);
    node.dirty = false;
    node.unmerged = false;
    bound.scanner.set_snapshot(ScanSnapshot {
        items: vec![node],
        volume_free_bytes: 0,
        volume_total_bytes: 0,
    });
    let report = bound.storage.scan_now(project.id()).await.unwrap();
    let item = report
        .items
        .iter()
        .find(|item| item.rel_path == rel)
        .expect("worktree item");
    assert!(matches!(item.class, StorageClass::Auto { .. }));
}

#[tokio::test]
async fn release_in_place_is_noop() {
    let fx = fixture();
    let (_git, project, service, agent) = spawn_in_place(&fx).await;
    service.release_workspace(agent.id(), None).await.unwrap();
    let saved = agent_row(&service, agent.id()).await;
    assert_eq!(saved.workspace().unwrap().cwd(), project.root());
    assert_eq!(fx.workspace.removed().len(), 0);
}

//! Disk warn notes, pause admission, cleanup profile and recovery.

use super::fx::{Fx, fx};
use kas_app::ports::{DeviceProfile, LimitsMode, StoredResources};
use kas_app::testing::{
    FakeHostProbe, FakeProcessScript, FakeSettingsRepo, mark_bare_git_committed, scanned,
};
use kas_app::{
    CommandLimits, ProjectScope, ProjectService, ResourceGovernor, RunCommandRequest, StorageDeps,
    StorageService,
};
use kas_domain::{
    AgentKind, CommandClass, CommandStatus, IsolationMode, PermissionMode, QueueReason,
    StorageItemKind, WaitMode,
};
use std::sync::Arc;

const GIB: u64 = 1 << 30;

async fn seed_coordinator(fx: &Fx) {
    fx.spawn_agent(
        "coord",
        "lead",
        AgentKind::Coordinator,
        PermissionMode::Manual,
    )
    .await
    .unwrap();
}

async fn volume_at(fx: &Fx, storage: &StorageService, free_gib: u64, total_gib: u64) {
    fx.scanner
        .set_volume_space(free_gib.saturating_mul(GIB), total_gib.saturating_mul(GIB));
    storage.check_disk().await;
}

fn assert_queued_disk(status: &CommandStatus, free_percent: u8) {
    assert!(
        matches!(
            status,
            CommandStatus::Queued {
                reason: QueueReason::Disk { free_percent: got },
                ..
            } if *got == free_percent
        ),
        "expected disk queue at {free_percent} %, got {status:?}"
    );
}

fn dedicated_storage(fx: &Fx) -> Arc<StorageService> {
    let settings = Arc::new(FakeSettingsRepo::new());
    let governor = Arc::new(ResourceGovernor::new(
        Arc::clone(&fx.deps.bus),
        settings as Arc<dyn kas_app::SettingsRepo>,
        Arc::new(FakeHostProbe::new()),
        StoredResources {
            profile: Some(DeviceProfile::Dedicated),
            limits_mode: LimitsMode::Manual,
            fast_indexing: true,
            light_lane: true,
        },
        CommandLimits::default(),
    ));
    StorageService::new(StorageDeps {
        data_dir: fx.project.root().join("data-dedicated"),
        governor,
        bus: Arc::clone(&fx.deps.bus),
        clock: Arc::clone(&fx.clock) as Arc<dyn kas_app::Clock>,
        marks: Arc::clone(&fx.marks) as Arc<dyn kas_app::StorageMarks>,
        scanner: Arc::clone(&fx.scanner) as Arc<dyn kas_app::StorageScanner>,
        workspace: Arc::clone(&fx.workspace) as Arc<dyn kas_app::Workspace>,
        agents: Arc::clone(&fx.deps.agents),
        projects: Arc::clone(&fx.deps.projects),
        deliverer: Arc::clone(&fx.deliverer) as Arc<dyn kas_app::MessageDeliverer>,
    })
}

#[tokio::test]
async fn warn_note_once_then_pause_queues_and_refuses_worktree() {
    let fx = fx().await;
    seed_coordinator(&fx).await;
    volume_at(&fx, &fx.storage, 30, 50).await;
    assert_eq!(fx.deliverer.recorded().len(), 0);

    volume_at(&fx, &fx.storage, 6, 50).await;
    assert_eq!(fx.deliverer.recorded().len(), 1);
    fx.storage.check_disk().await;
    assert_eq!(fx.deliverer.recorded().len(), 1);

    volume_at(&fx, &fx.storage, 4, 50).await;
    assert!(fx.storage.disk_paused(fx.project.id()));
    assert_eq!(fx.scanner.removed().len(), 0);
    assert!(fx.deliverer.recorded().len() >= 2);

    let (commands, _) = fx.commands_with(FakeProcessScript::hanging(1));
    let run = commands
        .run(RunCommandRequest {
            project: fx.project.id(),
            agent: None,
            argv: vec!["cargo".into(), "test".into()],
            cwd: None,
            class: Some(CommandClass::Test),
            wait: WaitMode::Detached,
            secrets: kas_app::ResolvedSecrets::empty(),
            env: Vec::new(),
            task: None,
            description: None,
        })
        .await
        .unwrap();
    assert_queued_disk(run.status(), 8);

    mark_bare_git_committed(fx.project.root(), "main");
    ProjectService::new(fx.deps.clone())
        .set_isolation(fx.project.id(), IsolationMode::Worktrees)
        .await
        .unwrap();
    let err = fx
        .spawn_agent("worker", "qa", AgentKind::Worker, PermissionMode::Auto)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("disk space low"));

    volume_at(&fx, &fx.storage, 30, 50).await;
    assert!(!fx.storage.disk_paused(fx.project.id()));
    commands.tick().await;
    let resumed = commands.get(ProjectScope::Owner, run.id()).unwrap();
    assert!(!matches!(resumed.status(), CommandStatus::Queued { .. }));
}

#[tokio::test]
async fn pause_to_warn_sends_no_note() {
    let fx = fx().await;
    seed_coordinator(&fx).await;
    volume_at(&fx, &fx.storage, 30, 50).await;
    volume_at(&fx, &fx.storage, 4, 50).await;
    assert!(fx.storage.disk_paused(fx.project.id()));
    let after_pause = fx.deliverer.recorded().len();
    assert_ne!(after_pause, 0);

    volume_at(&fx, &fx.storage, 8, 50).await;
    assert!(!fx.storage.disk_paused(fx.project.id()));
    assert_eq!(fx.deliverer.recorded().len(), after_pause);
}

#[tokio::test]
async fn dedicated_pause_runs_cleanup() {
    let fx = fx().await;
    seed_coordinator(&fx).await;
    let storage = dedicated_storage(&fx);
    let zone = storage.zone_root(&fx.project).await.unwrap();
    let scratch = zone.join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    fx.plant(vec![scanned(
        StorageItemKind::Other,
        "scratch",
        scratch,
        10,
    )]);
    storage.scan_now(fx.project.id()).await.unwrap();
    volume_at(&fx, &storage, 2, 50).await;
    assert_ne!(fx.scanner.removed().len(), 0);
}

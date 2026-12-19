//! Zone root, cached reports and temp redirection.

use super::fx::fx;
use kas_app::ports::{CommandRunner, ProgressParsers, SystemMonitor};
use kas_app::testing::{
    FakeCommandRunner, FakeProcessScript, FakeProgressParsers, FakeSettingsRepo, FakeSystemMonitor,
    sample_model,
};
use kas_app::{CommandDeps, CommandService, RunCommandRequest, build_agent_graph};
use kas_domain::{AgentKind, AgentName, CommandClass, PermissionMode, RoleName, WaitMode};
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn zone_root_defaults_to_dot_kas_and_writes_gitignore_once() {
    let fx = fx().await;
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    assert_eq!(zone, fx.project.root().join(".kas"));
    assert_eq!(
        std::fs::read_to_string(zone.join(".gitignore")).unwrap(),
        "*\n"
    );
    std::fs::write(zone.join(".gitignore"), "custom\n").unwrap();
    let again = fx.storage.zone_root(&fx.project).await.unwrap();
    assert_eq!(again, zone);
    assert_eq!(
        std::fs::read_to_string(zone.join(".gitignore")).unwrap(),
        "custom\n"
    );
    assert!(zone.join("README.txt").is_file());
}

#[tokio::test]
async fn zone_root_uses_storage_path_override() {
    let fx = fx().await;
    let override_dir = tempfile::tempdir().unwrap();
    let mut project = fx.project.clone();
    project
        .set_storage_path(Some(override_dir.path().to_path_buf()))
        .unwrap();
    fx.deps.projects.save(&project).await.unwrap();
    let zone = fx.storage.zone_root(&project).await.unwrap();
    assert_eq!(zone, override_dir.path());
    assert!(zone.join(".gitignore").is_file());
}

#[tokio::test]
async fn report_does_not_walk_on_the_request_path() {
    let fx = fx().await;
    let report = fx.storage.report(fx.project.id()).await.unwrap();
    assert!(report.scanning);
    assert_eq!(report.items.len(), 0);
    assert_eq!(fx.scanner.scan_count(), 0);
    for _ in 0..50 {
        if fx.scanner.scan_count() > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(fx.scanner.scan_count() > 0);
    let cached = fx.storage.report(fx.project.id()).await.unwrap();
    assert!(!cached.scanning);
}

#[tokio::test]
async fn scan_of_a_project_with_no_zone_creates_nothing() {
    let fx = fx().await;
    let zone = fx.project.root().join(".kas");
    assert!(!zone.exists());
    fx.storage.scan_now(fx.project.id()).await.unwrap();
    assert!(!zone.exists());
}

#[tokio::test]
async fn failed_scan_can_be_retried() {
    let fx = fx().await;
    fx.scanner.fail_next_scan();
    fx.storage.schedule_scan(fx.project.id());
    for _ in 0..50 {
        if fx.scanner.scan_count() >= 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(fx.scanner.scan_count(), 1);
    tokio::time::sleep(Duration::from_millis(50)).await;
    fx.storage.schedule_scan(fx.project.id());
    for _ in 0..50 {
        if fx.scanner.scan_count() >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(fx.scanner.scan_count() >= 2);
    let mut report = fx.storage.report(fx.project.id()).await.unwrap();
    for _ in 0..50 {
        if !report.scanning {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        report = fx.storage.report(fx.project.id()).await.unwrap();
    }
    assert!(!report.scanning);
}

#[tokio::test]
async fn spawned_agent_env_points_tmp_into_the_zone() {
    let fx = fx().await;
    let (agents, _mailbox) = build_agent_graph(fx.deps.clone());
    agents.bind_storage(Arc::clone(&fx.storage));
    agents
        .spawn(
            fx.project.id(),
            AgentName::new("worker").unwrap(),
            RoleName::new("qa").unwrap(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Auto,
        )
        .await
        .unwrap();
    let spec = &fx.connector.launches()[0];
    let expected = fx.project.root().join(".kas").join("tmp").join("worker");
    assert_eq!(
        spec.extra_env.get("TMPDIR"),
        Some(expected.to_str().unwrap())
    );
    assert_eq!(spec.extra_env.get("TEMP"), Some(expected.to_str().unwrap()));
    assert_eq!(spec.extra_env.get("TMP"), Some(expected.to_str().unwrap()));
    assert!(expected.is_dir());
}

#[tokio::test]
async fn command_env_points_tmp_into_the_zone() {
    let fx = fx().await;
    let runner = Arc::new(FakeCommandRunner::new());
    runner.push_script(FakeProcessScript {
        pid: Some(1),
        delay: None,
        rss_bytes: None,
        exit_code: 0,
        lines: vec!["ok".into()],
    });
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_admitting_load();
    let settings = Arc::new(FakeSettingsRepo::new());
    let commands = CommandService::new(
        CommandDeps {
            storage: Some(Arc::clone(&fx.storage)),
            settings: settings as Arc<dyn kas_app::SettingsRepo>,
            projects: Arc::clone(&fx.deps.projects),
            agents: Arc::clone(&fx.deps.agents),
            deliverer: Arc::new(kas_app::NoopDeliverer) as Arc<dyn kas_app::MessageDeliverer>,
            bus: Arc::clone(&fx.deps.bus),
            ids: Arc::clone(&fx.deps.ids),
            clock: Arc::clone(&fx.clock) as Arc<dyn kas_app::Clock>,
            parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
            monitor: monitor as Arc<dyn SystemMonitor>,
            runner: Arc::clone(&runner) as Arc<dyn CommandRunner>,
        },
        Arc::clone(&fx.governor),
    );
    commands
        .run(RunCommandRequest {
            env: Vec::new(),
            wait: WaitMode::Detached,
            class: Some(CommandClass::Other),
            cwd: None,
            argv: vec!["printf".into(), "ok".into()],
            agent: None,
            project: fx.project.id(),
        })
        .await
        .unwrap();
    for _ in 0..50 {
        if !runner.spawn_envs().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let env = runner.spawn_envs();
    assert_eq!(env.len(), 1);
    let expected = fx.project.root().join(".kas").join("tmp").join("ui");
    for key in ["TMPDIR", "TEMP", "TMP"] {
        let value = env[0]
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone());
        assert_eq!(value.as_deref(), expected.to_str());
    }
}

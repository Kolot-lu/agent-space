//! However many callers ask at once, one provider check runs and they share it.
//! The provider CLI is a shell script that records every start.
#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::spawner;
use kas_app::testing::{
    FakeArtifactFetcher, FakeConnector, FakeInstallPlanner, FakeSettingsRepo, InMemorySecretStore,
    RecordingEventBus,
};
use kas_app::{AgentConnector, ProviderInstallPorts, ProviderSetupService, SettingsRepo};
use kas_domain::ProviderId;
use kas_providers::{AcpConnector, ProfileProviderSetup, ProviderRegistry, SearchRoots};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const CALLERS: usize = 50;

struct CountingCli {
    dir: tempfile::TempDir,
}

impl CountingCli {
    /// A CLI that records its arguments, stays alive for `seconds` and exits with `code`.
    fn new(seconds: &str, code: u8) -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let log = dir.path().join("starts");
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nsleep {seconds}\necho 1.0.0\nexit {code}\n",
            log.display()
        );
        let path = dir.path().join("cursor-agent");
        std::fs::write(&path, script).expect("write cli");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        Self { dir }
    }

    fn path(&self) -> PathBuf {
        self.dir.path().join("cursor-agent")
    }

    fn starts(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("starts"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn cursor() -> ProviderId {
    ProviderId::new("cursor").expect("id")
}

async fn settings_with(binary: &Path) -> Arc<FakeSettingsRepo> {
    let settings = Arc::new(FakeSettingsRepo::new());
    settings
        .save_provider_binary(&cursor(), binary)
        .await
        .expect("binary");
    settings
}

async fn setup_service(cli: &CountingCli) -> Arc<ProviderSetupService> {
    let settings = settings_with(&cli.path()).await;
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(cursor(), true);
    let probe = ProfileProviderSetup::new(
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        SearchRoots::new(cli.dir.path().to_path_buf(), Vec::new()),
        spawner(),
    );
    Arc::new(ProviderSetupService::new(
        connector,
        Arc::new(probe),
        Arc::new(InMemorySecretStore::new()),
        settings,
        Arc::new(RecordingEventBus::new()),
        ProviderInstallPorts {
            planner: Arc::new(FakeInstallPlanner::new()),
            fetcher: Arc::new(FakeArtifactFetcher::new()),
            providers_root: cli.dir.path().join("providers"),
        },
    ))
}

async fn all_status(service: &Arc<ProviderSetupService>) {
    let calls = (0..CALLERS).map(|_| async { service.status(&cursor()).await });
    for result in futures::future::join_all(calls).await {
        result.expect("status");
    }
}

#[tokio::test]
async fn concurrent_status_checks_start_the_cli_once() {
    for code in [0, 1] {
        let cli = CountingCli::new("0.5", code);
        let service = setup_service(&cli).await;

        all_status(&service).await;

        // One version probe and one sign-in status command.
        assert_eq!(cli.starts().len(), 2, "exit {code}: {:?}", cli.starts());
        all_status(&service).await;
        assert_eq!(cli.starts().len(), 4, "a later check starts again");
    }
}

#[tokio::test]
async fn concurrent_health_checks_start_the_cli_once() {
    let cli = CountingCli::new("0.5", 0);
    let registry = ProviderRegistry::with_builtins().expect("registry");
    let connector = AcpConnector::new(registry.with_spawner(spawner()))
        .with_settings(settings_with(&cli.path()).await);
    let provider = cursor();

    let calls = (0..CALLERS).map(|_| connector.check(&provider));
    let health = futures::future::join_all(calls).await;

    assert!(health.iter().all(|row| row.installed));
    assert_eq!(cli.starts().len(), 1, "{:?}", cli.starts());
}

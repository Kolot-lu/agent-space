//! Provider setup WebSocket: install progress then ready.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::support::{bind_ui, expect_install_progress_and_ready};
use kas_app::InstallPlanner;
use kas_app::testing::{FakeConnector, FakeInstallPlanner, FakeSettingsRepo, InMemorySecretStore};
use kas_domain::ProviderId;
use kas_protocol::{Command, RequestId};
use kas_server::testing::send_request;
use std::sync::Arc;

#[tokio::test]
async fn provider_install_emits_progress_then_state_changed() {
    let root = tempfile::tempdir().expect("temp");
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(ProviderId::new("claude").expect("id"), true);
    let planner = Arc::new(FakeInstallPlanner::new());
    planner.set_plan(kas_app::testing::sample_plan(
        ProviderId::new("claude").expect("id"),
        "1.0.0",
        "claude",
    ));
    let mut ws = bind_ui(
        root.path(),
        connector,
        Arc::new(InMemorySecretStore::new()),
        Arc::new(FakeSettingsRepo::new()),
        Arc::clone(&planner) as Arc<dyn InstallPlanner>,
    )
    .await;
    send_request(
        &mut ws,
        RequestId(1),
        Command::ProviderInstall {
            provider: "claude".into(),
        },
    )
    .await;
    expect_install_progress_and_ready(&mut ws).await;
}

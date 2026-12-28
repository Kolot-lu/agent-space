//! Registry + health checks for the `claude` profile (no live Claude CLI).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use agent_client_protocol::v1::schema::NewSessionRequest;
use kas_app::testing::FakeSettingsRepo;
use kas_app::{AgentConnector, SettingsRepo};
use kas_domain::ProviderId;
use kas_providers::{ProviderProfile, ProviderRegistry, session_additional_directories};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn registry_resolves_claude() {
    let registry = ProviderRegistry::with_claude().expect("claude registry");
    let id = ProviderId::new("claude").unwrap();
    let profile = registry.get(&id).expect("profile");
    assert_eq!(profile.provider().as_str(), "claude");
}

#[tokio::test]
async fn check_claude_without_live_env_skips_login() {
    crate::common::assert_live_check_env_unset();
    let dir = tempfile::tempdir().expect("tempdir");
    let stub = crate::common::write_version_stub(dir.path(), "claude-agent-acp", "stub-1.0.0");
    let mut registry = ProviderRegistry::new();
    registry.insert(ProviderProfile::new(
        ProviderId::new("claude").unwrap(),
        stub,
        Vec::new(),
        BTreeMap::new(),
    ));
    let id = ProviderId::new("claude").unwrap();
    // A chosen CLI, so the result does not depend on a Claude Code on this computer.
    let cli = crate::common::write_version_stub(dir.path(), "claude", "stub-cli");
    let settings = Arc::new(FakeSettingsRepo::new());
    settings
        .save_provider_binary(&id, &cli)
        .await
        .expect("chosen CLI");
    let connector = crate::common::connector(registry).with_settings(settings);
    let health = connector.check(&id).await;
    crate::common::assert_skipped_login_health(&health, "stub-1.0.0");
}

#[tokio::test]
async fn check_fake_still_ok_alongside_claude() {
    let fake_bin = PathBuf::from(env!("CARGO_BIN_EXE_fake-acp-agent"));
    let mut registry = ProviderRegistry::with_claude().expect("claude");
    registry.insert(ProviderProfile::fake(fake_bin).expect("fake"));
    let connector = crate::common::connector(registry);
    let fake = ProviderId::new("fake").unwrap();
    let health = connector.check(&fake).await;
    assert!(health.installed);
    assert_eq!(health.logged_in, Some(true));
    assert_eq!(health.version.as_deref(), Some("fake"));
}

#[test]
fn session_new_sends_additional_directories_when_capable() {
    let claude = ProviderProfile::claude().expect("claude");
    let extra = PathBuf::from("/wt/frontend");
    let dirs = session_additional_directories(&claude, std::slice::from_ref(&extra));
    assert_eq!(dirs, vec![extra.clone()]);
    let request = NewSessionRequest::new("/wt/backend").additional_directories(dirs);
    let json = serde_json::to_value(&request).expect("serialize");
    assert_eq!(
        json,
        json!({
            "cwd": "/wt/backend",
            "mcpServers": [],
            "additionalDirectories": ["/wt/frontend"]
        })
    );
    let cursor = ProviderProfile::cursor().expect("cursor");
    assert_eq!(
        session_additional_directories(&cursor, &[extra]),
        Vec::<PathBuf>::new()
    );
}

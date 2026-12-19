//! Registry + health checks for the `claude` profile (no live Claude CLI).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::AgentConnector;
use kas_domain::ProviderId;
use kas_providers::{AcpConnector, ProviderProfile, ProviderRegistry};
use std::collections::BTreeMap;
use std::path::PathBuf;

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
    let connector = AcpConnector::new(registry);
    let id = ProviderId::new("claude").unwrap();
    let health = connector.check(&id).await;
    crate::common::assert_skipped_login_health(&health, "stub-1.0.0");
}

#[tokio::test]
async fn check_fake_still_ok_alongside_claude() {
    let fake_bin = PathBuf::from(env!("CARGO_BIN_EXE_fake-acp-agent"));
    let mut registry = ProviderRegistry::with_claude().expect("claude");
    registry.insert(ProviderProfile::fake(fake_bin).expect("fake"));
    let connector = AcpConnector::new(registry);
    let fake = ProviderId::new("fake").unwrap();
    let health = connector.check(&fake).await;
    assert!(health.installed);
    assert_eq!(health.logged_in, Some(true));
    assert_eq!(health.version.as_deref(), Some("fake"));
}

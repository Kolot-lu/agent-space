//! Registry + health checks for the `claude` profile (no live Claude CLI).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use as_app::AgentConnector;
use as_domain::ProviderId;
use as_providers::{AcpConnector, LIVE_PROVIDER_CHECK_ENV, ProviderProfile, ProviderRegistry};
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
    assert!(
        std::env::var(LIVE_PROVIDER_CHECK_ENV).is_err(),
        "tests must not set {LIVE_PROVIDER_CHECK_ENV}"
    );
    let dir = tempfile::tempdir().expect("tempdir");
    let stub = dir.path().join("claude-agent-acp");
    std::fs::write(
        &stub,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo stub-1.0.0; exit 0; fi\nexit 1\n",
    )
    .expect("write stub");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&stub).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&stub, perms).unwrap();
    }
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
    assert!(health.installed, "stub adapter should count as installed");
    assert_eq!(health.version.as_deref(), Some("stub-1.0.0"));
    assert_eq!(health.logged_in, None);
    assert!(
        health
            .problems
            .iter()
            .any(|problem| problem.contains(LIVE_PROVIDER_CHECK_ENV)),
        "expected skip note, got {:?}",
        health.problems
    );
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

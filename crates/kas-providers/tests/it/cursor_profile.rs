//! Registry + health checks for the `cursor` profile (no live cursor-agent).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::AgentConnector;
use kas_domain::ProviderId;
use kas_providers::{
    AcpConnector, HeadlessConnector, ProviderProfile, ProviderRegistry, RoutingConnector,
    parse_headless_fixture,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[test]
fn registry_resolves_cursor() {
    let registry = ProviderRegistry::with_cursor().expect("cursor registry");
    let id = ProviderId::new("cursor").unwrap();
    let profile = registry.get(&id).expect("profile");
    assert_eq!(profile.provider().as_str(), "cursor");
}

#[test]
fn builtins_register_cursor_alongside_claude() {
    let registry = ProviderRegistry::with_builtins().expect("builtins");
    assert!(registry.get(&ProviderId::new("claude").unwrap()).is_ok());
    assert!(registry.get(&ProviderId::new("cursor").unwrap()).is_ok());
}

#[tokio::test]
async fn check_cursor_without_live_env_skips_login() {
    crate::common::assert_live_check_env_unset();
    let dir = tempfile::tempdir().expect("tempdir");
    let stub = crate::common::write_version_stub(dir.path(), "cursor-agent", "stub-cursor-1.0.0");
    let mut registry = ProviderRegistry::new();
    registry.insert(ProviderProfile::new(
        ProviderId::new("cursor").unwrap(),
        stub,
        vec!["acp".to_owned()],
        BTreeMap::new(),
    ));
    let connector = AcpConnector::new(registry);
    let id = ProviderId::new("cursor").unwrap();
    let health = connector.check(&id).await;
    crate::common::assert_skipped_login_health(&health, "stub-cursor-1.0.0");
}

#[test]
fn headless_fixture_parses_to_events() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cursor/headless.jsonl");
    let events = parse_headless_fixture(&path);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, kas_domain::AgentEventKind::AssistantText { text } if text.contains("Hi!"))),
        "expected assistant text, got {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, kas_domain::AgentEventKind::TurnFinished { .. })),
        "expected turn finished"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, kas_domain::AgentEventKind::Started)),
        "expected started from init"
    );
}

#[test]
fn routing_selects_headless_when_acp_unavailable() {
    let mut profile = ProviderProfile::cursor().expect("cursor");
    profile = profile.with_acp_available(false);
    assert!(profile.uses_headless());
    let mut registry = ProviderRegistry::new();
    registry.insert(profile);
    let _routing = RoutingConnector::new(registry.clone());
    let _headless = HeadlessConnector::new(registry);
}

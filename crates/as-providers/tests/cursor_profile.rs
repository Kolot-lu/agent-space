//! Registry + health checks for the `cursor` profile (no live cursor-agent).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use as_app::AgentConnector;
use as_domain::ProviderId;
use as_providers::{
    AcpConnector, HeadlessConnector, LIVE_PROVIDER_CHECK_ENV, ProviderProfile, ProviderRegistry,
    RoutingConnector, parse_headless_fixture,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[test]
fn registry_resolves_cursor() {
    let registry = ProviderRegistry::with_cursor().expect("cursor registry");
    let id = ProviderId::new("cursor").unwrap();
    let profile = registry.get(&id).expect("profile");
    assert_eq!(profile.provider().as_str(), "cursor");
    assert_eq!(profile.args(), &["acp".to_owned()]);
    assert!(profile.acp_available());
    assert!(!profile.uses_headless());
}

#[test]
fn builtins_register_cursor_alongside_claude() {
    let registry = ProviderRegistry::with_builtins().expect("builtins");
    assert!(registry.get(&ProviderId::new("claude").unwrap()).is_ok());
    assert!(registry.get(&ProviderId::new("cursor").unwrap()).is_ok());
}

#[tokio::test]
async fn check_cursor_without_live_env_skips_login() {
    assert!(
        std::env::var(LIVE_PROVIDER_CHECK_ENV).is_err(),
        "tests must not set {LIVE_PROVIDER_CHECK_ENV}"
    );
    let dir = tempfile::tempdir().expect("tempdir");
    let stub = common::write_version_stub(dir.path(), "cursor-agent", "stub-cursor-1.0.0");
    let mut registry = ProviderRegistry::new();
    registry.insert(
        ProviderProfile::new(
            ProviderId::new("cursor").unwrap(),
            stub,
            vec!["acp".to_owned()],
            BTreeMap::new(),
        )
        .with_headless(
            None,
            vec![
                "-p".to_owned(),
                "--trust".to_owned(),
                "--output-format".to_owned(),
                "stream-json".to_owned(),
            ],
        ),
    );
    let connector = AcpConnector::new(registry);
    let id = ProviderId::new("cursor").unwrap();
    let health = connector.check(&id).await;
    assert!(
        health.installed,
        "stub cursor-agent should count as installed"
    );
    assert_eq!(health.version.as_deref(), Some("stub-cursor-1.0.0"));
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

#[test]
fn headless_fixture_parses_to_events() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cursor/headless.jsonl");
    let events = parse_headless_fixture(&path);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, as_domain::AgentEventKind::AssistantText { text } if text.contains("Hi!"))),
        "expected assistant text, got {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, as_domain::AgentEventKind::TurnFinished { .. })),
        "expected turn finished"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, as_domain::AgentEventKind::Started)),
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

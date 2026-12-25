//! Unit tests for [`super::ProviderRegistry`].

use super::*;
use crate::catalog::{CatalogSource, catalog_snapshot, fixture_path};
use crate::profile::ProviderProfile;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[test]
fn resolves_claude_provider_id() {
    let registry = ProviderRegistry::with_claude().expect("claude registry");
    let id = ProviderId::new("claude").expect("id");
    let profile = registry.get(&id).expect("profile");
    assert_eq!(profile.provider().as_str(), "claude");
}

#[test]
fn resolves_cursor_provider_id() {
    let registry = ProviderRegistry::with_cursor().expect("cursor registry");
    let id = ProviderId::new("cursor").expect("id");
    let profile = registry.get(&id).expect("profile");
    assert_eq!(profile.provider().as_str(), "cursor");
    assert_eq!(profile.args(), &["acp".to_owned()]);
}

#[test]
fn builtins_include_claude_cursor_and_opencode() {
    let registry = ProviderRegistry::with_builtins().expect("builtins");
    assert!(
        registry
            .get(&ProviderId::new("claude").expect("id"))
            .is_ok()
    );
    assert!(
        registry
            .get(&ProviderId::new("cursor").expect("id"))
            .is_ok()
    );
    assert!(
        registry
            .get(&ProviderId::new("opencode").expect("id"))
            .is_ok()
    );
}

#[test]
fn builtin_and_fake_expose_expected_capabilities() {
    let builtins = ProviderRegistry::with_builtins().expect("builtins");
    let claude = builtins
        .get(&ProviderId::new("claude").expect("id"))
        .expect("claude");
    claude.assert_mcp_load_capabilities();
    assert!(claude.supports_steering());
    assert_eq!(claude.skills_dir(), Some(".claude/skills"));
    assert_eq!(
        claude.capabilities().env_deny(),
        Some(kas_app::EnvDenyStyle::ClaudeSessionSettings)
    );
    let cursor = builtins
        .get(&ProviderId::new("cursor").expect("id"))
        .expect("cursor");
    cursor.assert_mcp_load_capabilities();
    assert!(!cursor.supports_steering());
    assert_eq!(cursor.skills_dir(), None);
    assert_eq!(
        cursor.capabilities().env_deny(),
        Some(kas_app::EnvDenyStyle::CursorCliConfig)
    );
    let opencode = builtins
        .get(&ProviderId::new("opencode").expect("id"))
        .expect("opencode");
    opencode.assert_mcp_load_capabilities();
    assert!(!opencode.supports_steering());
    assert_eq!(opencode.skills_dir(), None);
    assert_eq!(
        opencode.capabilities().env_deny(),
        Some(kas_app::EnvDenyStyle::OpenCodeConfig)
    );
    assert!(opencode.capabilities().extra_dirs());
    let fake_reg =
        ProviderRegistry::with_fake(PathBuf::from("fake-acp-agent")).expect("fake registry");
    let fake = fake_reg
        .get(&ProviderId::new("fake").expect("id"))
        .expect("fake");
    fake.assert_mcp_load_capabilities();
    assert!(fake.supports_steering());
    assert_eq!(fake.skills_dir(), None);
    assert_eq!(fake.capabilities().env_deny(), None);
}

/// Adding a provider is insert-only: no edits outside profiles/registry.
#[test]
fn insert_extra_profile_without_touching_builtins() {
    let mut registry = ProviderRegistry::with_builtins().expect("builtins");
    let extra = ProviderProfile::new(
        ProviderId::new("extra-fake").expect("id"),
        PathBuf::from("extra-bin"),
        Vec::new(),
        BTreeMap::new(),
    )
    .with_supports_mcp(true);
    registry.insert(extra);
    let profile = registry
        .get(&ProviderId::new("extra-fake").expect("id"))
        .expect("extra");
    assert!(profile.supports_mcp());
    assert!(!profile.supports_load());
    assert!(
        registry
            .get(&ProviderId::new("claude").expect("id"))
            .is_ok()
    );
}

#[test]
fn list_models_returns_profile_fallbacks() {
    let registry = ProviderRegistry::with_builtins().expect("builtins");
    let fake = ProviderRegistry::with_fake(PathBuf::from("fake-acp-agent")).expect("fake registry");
    let claude = registry
        .list_models(&ProviderId::new("claude").expect("id"))
        .expect("claude models");
    let cursor = registry
        .list_models(&ProviderId::new("cursor").expect("id"))
        .expect("cursor models");
    let opencode = registry
        .list_models(&ProviderId::new("opencode").expect("id"))
        .expect("opencode models");
    let fake_models = fake
        .list_models(&ProviderId::new("fake").expect("id"))
        .expect("fake models");
    assert_eq!(claude.source(), CatalogSource::Fallback);
    assert_eq!(cursor.source(), CatalogSource::Fallback);
    assert_eq!(opencode.source(), CatalogSource::Fallback);
    assert_eq!(fake_models.source(), CatalogSource::Fallback);
    insta::assert_json_snapshot!("fallback_claude", catalog_snapshot(&claude));
    insta::assert_json_snapshot!("fallback_cursor", catalog_snapshot(&cursor));
    insta::assert_json_snapshot!("fallback_opencode", catalog_snapshot(&opencode));
    insta::assert_json_snapshot!("fallback_fake", catalog_snapshot(&fake_models));
}

#[test]
fn discover_from_claude_fixture() {
    let registry = ProviderRegistry::with_claude().expect("claude");
    let provider = ProviderId::new("claude").expect("id");
    let text = fs::read_to_string(fixture_path("claude/model-catalog.json")).expect("read");
    let value: Value = serde_json::from_str(&text).expect("json");
    let catalog = registry
        .discover_models_from_json(&provider, &value)
        .expect("discover");
    assert_eq!(catalog.source(), CatalogSource::Discovered);
    assert!(catalog.models().len() > 5);
}

#[test]
fn compaction_signal_is_data_on_each_profile() {
    let registry = ProviderRegistry::with_builtins().expect("builtins");
    let signal = |name: &str| {
        registry
            .get(&ProviderId::new(name).expect("id"))
            .expect("profile")
            .capabilities()
            .compaction_signal()
    };
    assert!(signal("claude"));
    assert!(!signal("cursor"));
    assert!(!signal("opencode"));
}

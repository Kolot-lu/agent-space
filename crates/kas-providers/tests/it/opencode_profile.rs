//! Registry + health checks for the `opencode` profile (no live opencode unless gated).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::AgentConnector;
use kas_domain::{PermissionMode, ProviderId};
use kas_providers::{
    LIVE_PROVIDER_CHECK_ENV, LaunchEnvKind, ModeConfigMap, ModelConfigStyle, ProviderProfile,
    ProviderRegistry, parse_models_from_session_new,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[test]
fn registry_resolves_opencode() {
    let registry = ProviderRegistry::with_opencode().expect("opencode registry");
    let id = ProviderId::new("opencode").unwrap();
    let profile = registry.get(&id).expect("profile");
    assert_eq!(profile.provider().as_str(), "opencode");
    assert_eq!(profile.args(), &["acp".to_owned()]);
}

#[test]
fn builtins_register_opencode_alongside_claude_and_cursor() {
    let registry = ProviderRegistry::with_builtins().expect("builtins");
    assert!(registry.get(&ProviderId::new("claude").unwrap()).is_ok());
    assert!(registry.get(&ProviderId::new("cursor").unwrap()).is_ok());
    assert!(registry.get(&ProviderId::new("opencode").unwrap()).is_ok());
}

#[test]
fn profile_data_replaces_former_name_matches() {
    let profile = ProviderProfile::opencode().expect("opencode");
    let mode = profile.mode_config().expect("mode map");
    assert_eq!(
        mode,
        ModeConfigMap {
            manual: "build",
            accept_edits: "build",
            auto: "build",
        }
    );
    assert_eq!(mode.value(PermissionMode::Manual), "build");
    assert_eq!(profile.model_config(), Some(ModelConfigStyle::Passthrough));
    let setup = profile.setup().expect("setup");
    assert_eq!(setup.detect_cli, "opencode");
    assert_eq!(setup.status_argv, &["auth", "list"]);
    assert!(matches!(
        setup.launch,
        LaunchEnvKind::BinaryOverride { api_key_env: None }
    ));
    assert!(setup.health_check.is_some());
    let auth = (setup.auth_parse)("└  1 credentials\n").expect("auth");
    assert!(auth.logged_in);
    assert!(setup.sign_in_hosts.contains(&"opencode.ai"));
    assert!(profile.supports_permission_mode(PermissionMode::Manual));
    assert!(profile.supports_permission_mode(PermissionMode::AcceptEdits));
    assert!(profile.supports_permission_mode(PermissionMode::Auto));
    for (mode, base) in [
        (
            PermissionMode::Manual,
            r#"{"permission":{"*":"ask","read":"#,
        ),
        (
            PermissionMode::AcceptEdits,
            r#"{"permission":{"*":"ask","edit":"allow","read":"#,
        ),
    ] {
        let env = profile.permission_launch_env(mode);
        let content = env.get("OPENCODE_CONFIG_CONTENT").expect("content");
        assert!(content.starts_with(base), "{content}");
        assert!(content.contains(r#""*.env":"deny""#), "{content}");
    }
    assert!(profile.capabilities().extra_dirs());
}

#[test]
fn model_discovery_from_fixture() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/opencode/model-catalog.json");
    let text = std::fs::read_to_string(path).expect("read");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    let models = parse_models_from_session_new(&value);
    assert!(
        models
            .iter()
            .any(|entry| entry.id().as_str() == "opencode/big-pickle"),
        "{models:?}"
    );
    assert!(
        models
            .iter()
            .any(|entry| entry.id().as_str().starts_with("opencode-go/")),
        "{models:?}"
    );
}

#[tokio::test]
async fn check_opencode_without_live_env_skips_login() {
    crate::common::assert_live_check_env_unset();
    let dir = tempfile::tempdir().expect("tempdir");
    let stub = crate::common::write_version_stub(dir.path(), "opencode", "stub-opencode-1.19.6");
    let mut registry = ProviderRegistry::new();
    registry.insert(ProviderProfile::new(
        ProviderId::new("opencode").unwrap(),
        stub,
        vec!["acp".to_owned()],
        BTreeMap::new(),
    ));
    let connector = crate::common::connector(registry);
    let id = ProviderId::new("opencode").unwrap();
    let health = connector.check(&id).await;
    crate::common::assert_skipped_login_health(&health, "stub-opencode-1.19.6");
}

#[test]
#[ignore = "live opencode; set KAS_ALLOW_LIVE_PROVIDER_CHECK=1"]
fn live_opencode_binary_smoke() {
    assert_eq!(
        std::env::var(LIVE_PROVIDER_CHECK_ENV).as_deref(),
        Ok("1"),
        "refuse to run without {LIVE_PROVIDER_CHECK_ENV}=1"
    );
    let path = kas_providers::resolve_opencode_binary().expect("opencode on PATH");
    let output = std::process::Command::new(&path)
        .arg("--version")
        .output()
        .expect("version");
    assert!(output.status.success());
    let version = String::from_utf8_lossy(&output.stdout);
    assert!(!version.trim().is_empty(), "{version}");
}

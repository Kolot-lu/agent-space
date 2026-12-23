//! Live [`AcpModelDiscovery`] against `fake-acp-agent`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{LaunchPrep, ModelDiscovery, NoopLaunchPrep};
use kas_domain::ProviderId;
use kas_providers::{AcpModelDiscovery, ProviderProfile, ProviderRegistry};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn fake_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fake-acp-agent"))
}

fn script(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/scripts")
        .join(name)
}

fn discovery_with_script(
    script_name: &str,
    extra_env: BTreeMap<String, String>,
) -> AcpModelDiscovery {
    let mut env = extra_env;
    env.insert(
        "FAKE_ACP_SCRIPT".to_owned(),
        script(script_name).display().to_string(),
    );
    let profile = ProviderProfile::new(
        ProviderId::new("fake").expect("id"),
        fake_bin(),
        Vec::new(),
        env,
    );
    let mut registry = ProviderRegistry::new();
    registry.insert(profile);
    AcpModelDiscovery::new(
        registry.with_spawner(crate::common::spawner()),
        Arc::new(NoopLaunchPrep) as Arc<dyn LaunchPrep>,
    )
    .with_timeout(Duration::from_secs(3))
}

#[tokio::test]
async fn discovers_models_without_prompt_and_stops() {
    let prompt_log = tempfile::NamedTempFile::new().expect("log");
    let mut env = BTreeMap::new();
    env.insert(
        "FAKE_ACP_PROMPT_LOG".to_owned(),
        prompt_log.path().display().to_string(),
    );
    let discovery = discovery_with_script("discover-models.json", env);
    let provider = ProviderId::new("fake").expect("id");
    let models = discovery.discover(&provider).await.expect("discover");
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].id.as_str(), "opus");
    assert_eq!(models[0].display_name.as_deref(), Some("Opus"));
    assert_eq!(models[1].id.as_str(), "haiku");
    let log = std::fs::read_to_string(prompt_log.path()).unwrap_or_default();
    assert!(log.is_empty(), "session/prompt must not be sent: {log}");
}

#[tokio::test]
async fn empty_model_list_is_provider_error() {
    let discovery = discovery_with_script("discover-empty.json", BTreeMap::new());
    let provider = ProviderId::new("fake").expect("id");
    let err = discovery.discover(&provider).await.expect_err("empty");
    assert!(
        err.to_string().contains("empty") || err.to_string().contains("provider"),
        "{err}"
    );
}

#[tokio::test]
async fn hang_on_session_new_times_out() {
    let discovery = discovery_with_script("discover-hang.json", BTreeMap::new());
    let provider = ProviderId::new("fake").expect("id");
    let err = discovery.discover(&provider).await.expect_err("timeout");
    assert!(
        err.to_string().to_lowercase().contains("timed out"),
        "{}",
        err
    );
}

#[cfg(unix)]
#[tokio::test]
async fn discovery_timeout_kills_the_agent_tree() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pid_file = dir.path().join("sleeper.pid");
    let mut env = BTreeMap::new();
    env.insert(
        "FAKE_ACP_SLEEPER_PID_FILE".to_owned(),
        pid_file.display().to_string(),
    );
    let discovery = discovery_with_script("discover-hang.json", env);
    let provider = ProviderId::new("fake").expect("id");
    let _ = discovery.discover(&provider).await.expect_err("timeout");
    let sleeper = crate::common::read_sleeper_pid(&pid_file).await;
    crate::common::assert_gone(sleeper, Duration::from_secs(5)).await;
}

//! One-shot [`AcpAccountUsageProbe`] against `fake-acp-agent`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AccountUsageProbe, LaunchPrep, NoopLaunchPrep};
use kas_domain::ProviderId;
use kas_providers::{AcpAccountUsageProbe, ProviderProfile, ProviderRegistry};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn probe_with_script(script_name: &str) -> AcpAccountUsageProbe {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/scripts")
        .join(script_name);
    let mut env = BTreeMap::new();
    env.insert("FAKE_ACP_SCRIPT".to_owned(), script.display().to_string());
    let profile = ProviderProfile::new(
        ProviderId::new("fake").expect("id"),
        PathBuf::from(env!("CARGO_BIN_EXE_fake-acp-agent")),
        Vec::new(),
        env,
    );
    let mut registry = ProviderRegistry::new();
    registry.insert(profile);
    AcpAccountUsageProbe::new(
        registry.with_spawner(crate::common::spawner()),
        Arc::new(NoopLaunchPrep) as Arc<dyn LaunchPrep>,
    )
}

#[tokio::test]
async fn reads_quota_without_a_session() {
    let provider = ProviderId::new("fake").expect("id");
    let usage = probe_with_script("quota.json")
        .read(&provider)
        .await
        .expect("read")
        .expect("a snapshot");
    assert_eq!(usage.provider.as_str(), "fake");
    assert_eq!(usage.pools.len(), 1);
}

#[tokio::test]
async fn a_provider_without_quota_gives_nothing() {
    let provider = ProviderId::new("fake").expect("id");
    let found = probe_with_script("basic.json")
        .read(&provider)
        .await
        .expect("read");
    assert!(found.is_none());
}

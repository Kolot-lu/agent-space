//! Resource settings survive reopen; legacy command limits load as Manual.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{CommandLimits, DeviceProfile, LimitsMode, SettingsRepo, StoredResources};
use tempfile::tempdir;

#[tokio::test]
async fn resources_round_trip_across_reopen() {
    let dir = tempdir().expect("temp");
    let path = dir.path().join("store.db");
    let stored = StoredResources {
        profile: Some(DeviceProfile::Dedicated),
        limits_mode: LimitsMode::Manual,
        fast_indexing: false,
        light_lane: false,
    };
    {
        let store = kas_store::open(&path).expect("open");
        store
            .settings()
            .save_resources(&stored)
            .await
            .expect("save");
    }
    let store = kas_store::open(&path).expect("reopen");
    let loaded = store.settings().load_resources().await.expect("load");
    assert_eq!(loaded, stored);
}

#[tokio::test]
async fn missing_resources_with_legacy_limits_is_manual() {
    let dir = tempdir().expect("temp");
    let path = dir.path().join("store.db");
    let store = kas_store::open(&path).expect("open");
    store
        .settings()
        .save_command_limits(&CommandLimits::default())
        .await
        .expect("save limits");
    let loaded = store.settings().load_resources().await.expect("load");
    assert_eq!(loaded.limits_mode, LimitsMode::Manual);
    assert_eq!(loaded.profile, None);
    assert!(loaded.fast_indexing);
}

#[tokio::test]
async fn fresh_store_loads_auto() {
    let store = kas_store::Store::open_in_memory().expect("memory");
    let loaded = store.settings().load_resources().await.expect("load");
    assert_eq!(loaded.limits_mode, LimitsMode::Auto);
    assert_eq!(loaded.profile, None);
    assert!(loaded.fast_indexing);
}

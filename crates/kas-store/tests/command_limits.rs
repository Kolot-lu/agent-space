//! Command limits survive reopen through [`SettingsRepo`].

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{CommandLimits, MemoryPolicy, SettingsRepo};
use std::time::{SystemTime, UNIX_EPOCH};

#[tokio::test]
async fn command_limits_round_trip_across_reopen() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("kas-cmd-limits-{stamp}"));
    std::fs::create_dir_all(&dir).expect("temp");
    let path = dir.join("store.db");
    let limits = CommandLimits {
        heavy_cap: 3,
        min_ram_available_percent: 12,
        max_cpu_percent: 88,
        act_ram_percent: 97,
        memory_policy: MemoryPolicy::Auto,
    };
    {
        let store = kas_store::open(&path).expect("open");
        store
            .settings()
            .save_command_limits(&limits)
            .await
            .expect("save");
    }
    let store = kas_store::open(&path).expect("reopen");
    let loaded = store
        .settings()
        .load_command_limits()
        .await
        .expect("load")
        .expect("some limits");
    assert_eq!(loaded, limits);
    let _ = std::fs::remove_dir_all(&dir);
}

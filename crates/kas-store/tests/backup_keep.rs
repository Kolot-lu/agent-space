//! Daily backup keep setting survives reopen through [`SettingsRepo`].

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::SettingsRepo;
use tempfile::tempdir;

#[tokio::test]
async fn backup_keep_daily_round_trip_across_reopen() {
    let dir = tempdir().expect("temp");
    let path = dir.path().join("store.db");
    {
        let store = kas_store::open(&path).expect("open");
        store
            .settings()
            .save_backup_keep_daily(12)
            .await
            .expect("save");
    }
    let store = kas_store::open(&path).expect("reopen");
    let loaded = store
        .settings()
        .load_backup_keep_daily()
        .await
        .expect("load")
        .expect("some keep");
    assert_eq!(loaded, 12);
}

//! SQLite-only update settings checks: the V39 migration and the row round trip.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::{InstallMode, StoredUpdate, UpdateSettings, UpdateSettingsStore};
use kas_store::{LATEST, Store};
use rusqlite::Connection;

#[test]
fn v39_applies_on_a_v38_database() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("update-v38.db");
    common::load_fixture_sql(&path, 38);
    assert_eq!(common::pragma_version(&path), 38);
    kas_store::open(&path).expect("migrate v38");
    assert_eq!(common::pragma_version(&path), LATEST);
    let conn = Connection::open(&path).expect("reopen");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM update_settings", [], |row| row.get(0))
        .expect("table exists");
    assert_eq!(rows, 0);
}

#[tokio::test]
async fn missing_row_loads_defaults() {
    let store = Store::open_in_memory().expect("store");
    let stored = store.update_settings().load().await.unwrap();
    assert_eq!(stored, StoredUpdate::default());
    assert!(stored.settings.check);
    assert_eq!(stored.settings.install, InstallMode::WhenIdle);
}

#[tokio::test]
async fn settings_round_trip_and_overwrite() {
    let store = Store::open_in_memory().expect("store");
    let repo = store.update_settings();
    let first = StoredUpdate {
        settings: UpdateSettings {
            check: false,
            install: InstallMode::Manual,
        },
        skipped_version: Some("1.3.0".to_owned()),
        last_check_at: Some(1_798_000_000),
    };
    repo.save(&first).await.unwrap();
    assert_eq!(repo.load().await.unwrap(), first);
    let second = StoredUpdate {
        skipped_version: None,
        ..first
    };
    repo.save(&second).await.unwrap();
    assert_eq!(repo.load().await.unwrap(), second);
}

//! Migration V4 → latest keeps existing data and adds `provider_model_catalog`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::SettingsRepo;
use kas_domain::ProviderId;
use rusqlite::Connection;
use std::path::PathBuf;

#[tokio::test]
async fn v4_to_latest_preserves_binary_and_adds_catalog_table() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("kas-v5-mig-{stamp}"));
    std::fs::create_dir_all(&dir).expect("temp");
    let path = dir.join("migrate.db");
    {
        let store = kas_store::open(&path).expect("create latest");
        store
            .settings()
            .save_provider_binary(
                &ProviderId::new("claude").expect("id"),
                PathBuf::from("/bin/claude").as_path(),
            )
            .await
            .expect("save binary");
    }
    {
        let conn = Connection::open(&path).expect("open");
        // Roll back to a V4-shaped schema so reopen applies V5–V7.
        conn.execute_batch(
            r"
            DROP TABLE IF EXISTS provider_model_catalog;
            DROP TABLE IF EXISTS project_identity_undo;
            DROP TABLE IF EXISTS settings_command_limits;
            ALTER TABLE projects DROP COLUMN root;
            ALTER TABLE projects DROP COLUMN description;
            ALTER TABLE projects DROP COLUMN icon_kind;
            ALTER TABLE projects DROP COLUMN icon_value;
            ALTER TABLE projects DROP COLUMN icon_color;
            ALTER TABLE projects DROP COLUMN isolation;
            ALTER TABLE projects DROP COLUMN coordinator_can_edit_identity;
            ALTER TABLE agents DROP COLUMN workspace_kind;
            ",
        )
        .expect("strip post-v4 columns");
        conn.pragma_update(None, "user_version", 4u32)
            .expect("set v4");
    }
    let store = kas_store::open(&path).expect("migrate v4→latest");
    let loaded = store.settings().load().await.expect("settings");
    assert_eq!(loaded.provider_binaries.len(), 1);
    assert_eq!(loaded.provider_binaries[0].0.as_str(), "claude");
    let conn = Connection::open(&path).expect("reopen");
    let version: u32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version");
    assert_eq!(version, 8);
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='provider_model_catalog'",
            [],
            |row| row.get(0),
        )
        .expect("table");
    assert_eq!(exists, 1);
    let root_col: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('projects') WHERE name='root'",
            [],
            |row| row.get(0),
        )
        .expect("root col");
    assert_eq!(root_col, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

//! The build output budget persists across reopens and can return to the default.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::SettingsRepo;
use tempfile::tempdir;

#[tokio::test]
async fn budget_is_stored_and_cleared() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("kas.db");
    {
        let store = kas_store::open(&path).expect("open");
        assert_eq!(store.settings().load_build_budget().await.unwrap(), None);
        store.settings().save_build_budget(Some(42)).await.unwrap();
    }
    let store = kas_store::open(&path).expect("reopen");
    assert_eq!(
        store.settings().load_build_budget().await.unwrap(),
        Some(42)
    );
    store.settings().save_build_budget(None).await.unwrap();
    assert_eq!(store.settings().load_build_budget().await.unwrap(), None);
}

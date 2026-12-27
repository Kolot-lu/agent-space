//! Bind failure must not apply a staged restore (or otherwise mutate the data dir).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_daemon::ProviderClis;
use kas_daemon::{ComposeOptions, Config, compose};
use kas_store::RESTORE_PENDING;
use std::fs;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

#[tokio::test]
async fn compose_bind_failure_leaves_pending_restore_untouched() {
    let dir = tempfile::tempdir().expect("temp");
    let data_dir = dir.path().to_path_buf();
    let db_path = data_dir.join("kas.db");
    let pending_path = data_dir.join(RESTORE_PENDING);
    let db_bytes = b"live-kas-db-bytes-v1";
    let pending_bytes = b"staged-restore-pending-bytes-v1";
    fs::write(&db_path, db_bytes).expect("write kas.db");
    fs::write(&pending_path, pending_bytes).expect("write pending");

    let holder = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("hold port");
    let taken = holder.local_addr().expect("addr");

    let provider_clis = ProviderClis::Isolated(data_dir.join("provider-clis"));
    let options = ComposeOptions {
        config: Config::new(data_dir, "test-token".into(), taken, "fake".into()),
        fake_binary: Some(crate::common::fake_binary()),
        fake_script: None,
        secrets: Some(Arc::new(kas_app::testing::InMemorySecretStore::new())),
        local_offset: time::UtcOffset::UTC,
        fake_skills_dir: false,
        preview_ports: None,
        provider_clis,
    };
    let result = compose(options).await;
    let Err(err) = result else {
        panic!("compose must fail when bind addr is taken");
    };
    let msg = format!("{err:#}");
    assert!(
        msg.contains("bind") || msg.contains("Address already in use") || msg.contains("os error"),
        "unexpected error: {msg}"
    );

    assert_eq!(
        fs::read(&db_path).expect("read kas.db"),
        db_bytes,
        "kas.db must be unchanged after bind failure"
    );
    assert_eq!(
        fs::read(&pending_path).expect("read pending"),
        pending_bytes,
        "restore-pending.db must be unchanged after bind failure"
    );
    assert!(
        pending_path.is_file(),
        "pending file must still exist (restore must not have run)"
    );
    drop(holder);
}

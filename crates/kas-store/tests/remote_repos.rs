//! Remote device repositories against SQLite.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::suites;
use kas_store::open_in_memory;

#[tokio::test]
async fn paired_client_repo_suite() {
    let store = open_in_memory().expect("in-memory store opens");
    suites::remote_repos::run_clients(&store.paired_clients()).await;
}

#[tokio::test]
async fn remote_audit_repo_suite() {
    let store = open_in_memory().expect("in-memory store opens");
    suites::remote_repos::run_audit(&store.remote_audit()).await;
}

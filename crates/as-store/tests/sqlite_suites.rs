//! Runs every shared port suite against the SQLite store.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use as_app::testing::suites;
use as_store::{Store, open_in_memory};

fn memory_store() -> Store {
    open_in_memory().expect("in-memory store opens")
}

#[tokio::test]
async fn project_repo_suite() {
    let store = memory_store();
    suites::project_repo::run(&store.projects()).await;
}

#[tokio::test]
async fn agent_repo_suite() {
    let store = memory_store();
    suites::agent_repo::run(&store.agents()).await;
}

#[tokio::test]
async fn task_repo_suite() {
    let store = memory_store();
    suites::task_repo::run(&store.tasks()).await;
}

#[tokio::test]
async fn message_repo_suite() {
    let store = memory_store();
    suites::message_repo::run(&store.messages()).await;
}

#[tokio::test]
async fn permission_repo_suite() {
    let store = memory_store();
    suites::permission_repo::run(&store.permissions()).await;
}

#[tokio::test]
async fn event_log_suite() {
    let store = memory_store();
    suites::event_log::run(&store.event_log()).await;
}

#[tokio::test]
async fn open_twice_keeps_schema() {
    let dir = std::env::temp_dir().join(format!(
        "as-store-migrate-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("agent-space.db");
    let store = as_store::open(&path).expect("first open");
    drop(store);
    let store = as_store::open(&path).expect("second open");
    suites::project_repo::run(&store.projects()).await;
    let _ = std::fs::remove_dir_all(&dir);
}

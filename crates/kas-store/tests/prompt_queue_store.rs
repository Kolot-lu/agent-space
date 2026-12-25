//! SQLite queued-prompt checks: the shared suite, the V41 migration and cascade on agent delete.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::testing::suites;
use kas_app::{AgentRepo, ProjectRepo, PromptQueueRepo};
use kas_domain::{AgentId, ProjectId, QueuedPrompt, QueuedPromptId};
use kas_store::{LATEST, Store, open_in_memory};
use rusqlite::Connection;
use time::OffsetDateTime;
use uuid::Uuid;

async fn store_with_project() -> (Store, ProjectId) {
    let store = open_in_memory().expect("in-memory store opens");
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let row = common::sample_project(project, "queue-suite");
    store.projects().save(&row).await.expect("project");
    (store, project)
}

async fn save_agent(store: &Store, project: ProjectId, agent: AgentId) {
    let agents = store.agents();
    if agents.get(agent).await.expect("get").is_none() {
        let name = format!("a{}", agent.as_uuid().as_u128());
        let row = common::sample_worker(agent, project, &name);
        agents.save(&row).await.expect("agent");
    }
}

#[tokio::test]
async fn prompt_queue_suite() {
    let (store, project) = store_with_project().await;
    let repo = store.prompt_queue();
    suites::prompt_queue::run(&repo, |agent| {
        let store = store.clone();
        async move { save_agent(&store, project, agent).await }
    })
    .await;
}

#[tokio::test]
async fn deleting_the_agent_drops_its_queue() {
    let (store, project) = store_with_project().await;
    let agent = AgentId::from_uuid(Uuid::from_u128(7));
    save_agent(&store, project, agent).await;
    let queued = QueuedPrompt::new(
        QueuedPromptId::from_uuid(Uuid::from_u128(8)),
        agent,
        "after this turn".into(),
        Vec::new(),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("queued");
    let repo = store.prompt_queue();
    repo.save(&queued).await.expect("save");
    store.agents().delete(agent).await.expect("delete agent");
    assert_eq!(repo.list(agent).await.expect("list"), Vec::new());
}

#[test]
fn v41_applies_on_a_v40_database() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("queue-v40.db");
    common::load_fixture_sql(&path, 40);
    kas_store::open(&path).expect("migrate v40");
    assert_eq!(common::pragma_version(&path), LATEST);
    let conn = Connection::open(&path).expect("reopen");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM queued_prompts", [], |row| row.get(0))
        .expect("table exists");
    assert_eq!(rows, 0);
}

//! SQLite-only session policy checks: the V40 migration, a round trip across reopen and an
//! asleep agent row.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::{AgentRepo, LiveCap, ProjectRepo, SessionPolicy, SettingsRepo};
use kas_domain::{AgentCommand, AgentId, AgentStatus, ProjectId};
use kas_store::{LATEST, Store};
use rusqlite::Connection;
use uuid::Uuid;

#[test]
fn v40_applies_on_a_v39_database() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("sessions-v39.db");
    common::load_fixture_sql(&path, 39);
    assert_eq!(common::pragma_version(&path), 39);
    kas_store::open(&path).expect("migrate v39");
    assert_eq!(common::pragma_version(&path), LATEST);
    let conn = Connection::open(&path).expect("reopen");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM settings_session_policy", [], |row| {
            row.get(0)
        })
        .expect("table exists");
    assert_eq!(rows, 0);
}

#[tokio::test]
async fn policy_round_trip_across_reopen() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("store.db");
    let policy = SessionPolicy {
        worker_idle_minutes: 30,
        coordinator_idle_minutes: 0,
        sleep_on_task_done: false,
        live_cap: LiveCap::Manual { cap: 9 },
    };
    {
        let store = kas_store::open(&path).expect("open");
        assert_eq!(store.settings().load_session_policy().await.unwrap(), None);
        store.settings().save_session_policy(&policy).await.unwrap();
    }
    let store = kas_store::open(&path).expect("reopen");
    assert_eq!(
        store.settings().load_session_policy().await.unwrap(),
        Some(policy)
    );
}

#[tokio::test]
async fn asleep_agent_round_trips() {
    let store = Store::open_in_memory().expect("store");
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    store
        .projects()
        .save(&common::sample_project(project, "alpha"))
        .await
        .unwrap();
    let mut agent = common::sample_worker(AgentId::from_uuid(Uuid::from_u128(2)), project, "w");
    agent.apply(AgentCommand::Start).unwrap();
    agent.apply(AgentCommand::SessionReady).unwrap();
    agent.apply(AgentCommand::Sleep).unwrap();
    store.agents().save(&agent).await.unwrap();
    let loaded = store.agents().get(agent.id()).await.unwrap().unwrap();
    assert_eq!(loaded.status(), &AgentStatus::Asleep);
}

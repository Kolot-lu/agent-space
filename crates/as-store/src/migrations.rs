//! Ordered SQLite schema migrations using `PRAGMA user_version`.
//!
//! `rusqlite_migration` 2.x is not yet published against workspace `rusqlite` 0.44
//! (latest 2.9 pins 0.43), so migrations are applied here with the same
//! `user_version` scheme.

use crate::error::StoreError;
use rusqlite::Connection;

/// Schema V1: projects, agents, tasks, messages, permission requests, agent events.
///
/// Timestamps in typed columns are Unix nanoseconds (`i64` INTEGER).
/// Nested domain values round-trip via JSON `payload` / `kind_json` columns.
const V1: &str = r"
CREATE TABLE projects (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    created_at_nanos INTEGER NOT NULL
);

CREATE TABLE agents (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    name TEXT NOT NULL,
    payload TEXT NOT NULL,
    UNIQUE (project_id, name)
);

CREATE TABLE tasks (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    payload TEXT NOT NULL
);

CREATE TABLE messages (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    recipient_agent_id TEXT,
    created_at_nanos INTEGER NOT NULL,
    read_at_nanos INTEGER,
    payload TEXT NOT NULL
);

CREATE TABLE permission_requests (
    id TEXT PRIMARY KEY NOT NULL,
    agent_id TEXT NOT NULL,
    created_at_nanos INTEGER NOT NULL,
    is_pending INTEGER NOT NULL,
    payload TEXT NOT NULL
);

CREATE TABLE agent_events (
    agent_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    at_nanos INTEGER NOT NULL,
    kind_json TEXT NOT NULL,
    PRIMARY KEY (agent_id, seq)
);
";

/// Schema V2: persist project repos as JSON on `projects`.
const V2: &str = r"
ALTER TABLE projects ADD COLUMN repos_json TEXT NOT NULL DEFAULT '[]';
";

const LATEST: u32 = 2;

/// Applies pending migrations in order; each version runs in its own transaction.
pub(crate) fn to_latest(conn: &mut Connection) -> Result<(), StoreError> {
    let current: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > LATEST {
        return Err(StoreError::Internal(format!(
            "database user_version {current} is newer than supported {LATEST}"
        )));
    }
    if current < 1 {
        run_version(conn, 1, V1)?;
    }
    if current < 2 {
        run_version(conn, 2, V2)?;
    }
    Ok(())
}

fn run_version(conn: &mut Connection, version: u32, sql: &str) -> Result<(), StoreError> {
    let tx = conn.transaction()?;
    tx.execute_batch(sql)?;
    tx.pragma_update(None, "user_version", version)?;
    tx.commit()?;
    Ok(())
}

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

/// Schema V3: persisted model settings (global, project, role, last-used).
const V3: &str = r"
CREATE TABLE settings_global (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    coordinator_provider TEXT NOT NULL,
    coordinator_model TEXT NOT NULL,
    coordinator_reasoning_effort TEXT,
    worker_provider TEXT NOT NULL,
    worker_model TEXT NOT NULL,
    worker_reasoning_effort TEXT
);

CREATE TABLE settings_project (
    project_id TEXT PRIMARY KEY NOT NULL,
    coordinator_provider TEXT NOT NULL,
    coordinator_model TEXT NOT NULL,
    coordinator_reasoning_effort TEXT,
    worker_provider TEXT NOT NULL,
    worker_model TEXT NOT NULL,
    worker_reasoning_effort TEXT,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE TABLE settings_role (
    project_id TEXT NOT NULL,
    role TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    reasoning_effort TEXT,
    PRIMARY KEY (project_id, role),
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE TABLE settings_last_used (
    project_id TEXT PRIMARY KEY NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    reasoning_effort TEXT,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
";

/// Schema V4: chosen provider CLI path (the binary the user picked).
const V4: &str = r"
CREATE TABLE settings_provider_binary (
    provider TEXT PRIMARY KEY NOT NULL,
    path TEXT NOT NULL
);
";

/// Schema V5: discovered provider model catalogs.
const V5: &str = r"
CREATE TABLE provider_model_catalog (
    provider TEXT PRIMARY KEY NOT NULL,
    provider_version TEXT,
    discovered_at TEXT NOT NULL,
    models TEXT NOT NULL
);
";

/// Schema V6: project is a folder (root, description, icon, isolation) + agent `workspace_kind`.
const V6: &str = r"
ALTER TABLE projects ADD COLUMN root TEXT NOT NULL DEFAULT '';
ALTER TABLE projects ADD COLUMN description TEXT;
ALTER TABLE projects ADD COLUMN icon_kind TEXT NOT NULL DEFAULT 'monogram';
ALTER TABLE projects ADD COLUMN icon_value TEXT;
ALTER TABLE projects ADD COLUMN icon_color TEXT;
ALTER TABLE projects ADD COLUMN isolation TEXT NOT NULL DEFAULT 'worktrees';
UPDATE projects
SET root = COALESCE(json_extract(repos_json, '$[0].path'), root)
WHERE root = '' OR root IS NULL;
ALTER TABLE agents ADD COLUMN workspace_kind TEXT;
UPDATE agents SET workspace_kind = 'worktree';
";

/// Schema V7: coordinator identity-edit switch + one-step undo table.
const V7: &str = r"
ALTER TABLE projects ADD COLUMN coordinator_can_edit_identity INTEGER NOT NULL DEFAULT 1;
CREATE TABLE project_identity_undo (
    project_id TEXT PRIMARY KEY NOT NULL,
    identity TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
";

/// Schema V8: persisted command admission / memory-guard limits.
const V8: &str = r"
CREATE TABLE settings_command_limits (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    heavy_cap INTEGER NOT NULL,
    min_ram_available_percent INTEGER NOT NULL,
    max_cpu_percent INTEGER NOT NULL,
    act_ram_percent INTEGER NOT NULL,
    memory_policy TEXT NOT NULL
);
";

const LATEST: u32 = 8;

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
    if current < 3 {
        run_version(conn, 3, V3)?;
    }
    if current < 4 {
        run_version(conn, 4, V4)?;
    }
    if current < 5 {
        run_version(conn, 5, V5)?;
    }
    if current < 6 {
        run_version(conn, 6, V6)?;
    }
    if current < 7 {
        run_version(conn, 7, V7)?;
    }
    if current < 8 {
        run_version(conn, 8, V8)?;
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

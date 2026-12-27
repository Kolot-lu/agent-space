//! Ordered SQLite schema migrations using `PRAGMA user_version`.
//!
//! # Rules
//! - Append-only `const Vn` SQL; a shipped `Vn` is never edited (add a new version instead).
//! - Prefer additive changes (new tables/columns).
//! - Each version runs in its own transaction and sets `PRAGMA user_version`.
//!
//! # Fixtures
//! Schema fixtures live in `tests/fixtures/schema/v<N>.sql` for every `N` in `1..=LATEST`.
//! Before adding a new version, regenerate the latest fixture:
//! `cargo test -p kas-store generate_latest_schema_fixture -- --ignored --nocapture`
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
pub(crate) const V1: &str = r"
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
pub(crate) const V2: &str = r"
ALTER TABLE projects ADD COLUMN repos_json TEXT NOT NULL DEFAULT '[]';
";

/// Schema V3: persisted model settings (global, project, role, last-used).
pub(crate) const V3: &str = r"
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
pub(crate) const V4: &str = r"
CREATE TABLE settings_provider_binary (
    provider TEXT PRIMARY KEY NOT NULL,
    path TEXT NOT NULL
);
";

/// Schema V5: discovered provider model catalogs.
pub(crate) const V5: &str = r"
CREATE TABLE provider_model_catalog (
    provider TEXT PRIMARY KEY NOT NULL,
    provider_version TEXT,
    discovered_at TEXT NOT NULL,
    models TEXT NOT NULL
);
";

/// Schema V6: project is a folder (root, description, icon, isolation) + agent `workspace_kind`.
pub(crate) const V6: &str = r"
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
pub(crate) const V7: &str = r"
ALTER TABLE projects ADD COLUMN coordinator_can_edit_identity INTEGER NOT NULL DEFAULT 1;
CREATE TABLE project_identity_undo (
    project_id TEXT PRIMARY KEY NOT NULL,
    identity TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
";

/// Schema V8: persisted command admission / memory-guard limits.
pub(crate) const V8: &str = r"
CREATE TABLE settings_command_limits (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    heavy_cap INTEGER NOT NULL,
    min_ram_available_percent INTEGER NOT NULL,
    max_cpu_percent INTEGER NOT NULL,
    act_ram_percent INTEGER NOT NULL,
    memory_policy TEXT NOT NULL
);
";

/// Schema V9: how many daily backups to keep.
pub(crate) const V9: &str = r"
CREATE TABLE settings_backup_keep_daily (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    keep_daily INTEGER NOT NULL
);
";

/// Schema V10: persisted provider limit timers for auto-resume.
pub(crate) const V10: &str = r"
CREATE TABLE limit_timers (
    provider TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    resets_at TEXT,
    next_check_at TEXT NOT NULL,
    attempt INTEGER NOT NULL,
    agents TEXT NOT NULL
);
";

/// Schema V11: chat attachment records and mailbox message attachment ids.
pub(crate) const V11: &str = r"
CREATE TABLE attachments (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    mime TEXT NOT NULL,
    size INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX attachments_project_sha256 ON attachments (project_id, sha256);
ALTER TABLE messages ADD COLUMN attachments TEXT NOT NULL DEFAULT '[]';
";

/// Schema V12: latest account-usage snapshot per provider.
pub(crate) const V12: &str = r"
CREATE TABLE account_usage (
    provider TEXT PRIMARY KEY NOT NULL,
    observed_at TEXT NOT NULL,
    snapshot TEXT NOT NULL
);
";

/// Schema V13: project memory records, code map, summaries and the search index.
pub(crate) const V13: &str = include_str!("migrations/v13.sql");

/// Schema V14: persisted device profile and limits mode.
pub(crate) const V14: &str = r"
CREATE TABLE settings_resources (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    payload TEXT NOT NULL
);
";

/// Schema V15: project storage-path override and Auto/approval marks.
pub(crate) const V15: &str = r"
ALTER TABLE projects ADD COLUMN storage_path TEXT NULL;
CREATE TABLE storage_marks (
    project_id TEXT NOT NULL,
    rel_path TEXT NOT NULL,
    auto_since TEXT,
    approval_requested_by TEXT,
    PRIMARY KEY (project_id, rel_path),
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
";

/// Schema V16: plan nodes, edges and phases.
pub(crate) const V16: &str = r"
CREATE TABLE plan_nodes (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    parent_id TEXT,
    ord INTEGER NOT NULL,
    kind TEXT NOT NULL,
    payload TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
CREATE INDEX plan_nodes_project_parent_ord ON plan_nodes (project_id, parent_id, ord);

CREATE TABLE plan_edges (
    project_id TEXT NOT NULL,
    from_id TEXT NOT NULL,
    to_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    PRIMARY KEY (project_id, from_id, to_id, kind),
    FOREIGN KEY (from_id) REFERENCES plan_nodes(id) ON DELETE CASCADE,
    FOREIGN KEY (to_id) REFERENCES plan_nodes(id) ON DELETE CASCADE
);

CREATE TABLE plan_phases (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    number INTEGER NOT NULL,
    payload TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
CREATE INDEX plan_phases_project_number ON plan_phases (project_id, number);
";

/// Schema V17: rule metadata next to memory records of kind Rule.
pub(crate) const V17: &str = r"
CREATE TABLE rule_meta (
    record_id TEXT PRIMARY KEY NOT NULL REFERENCES memory_records(id) ON DELETE CASCADE,
    scope TEXT NOT NULL,
    source TEXT NOT NULL,
    reason TEXT,
    proposed_by TEXT NOT NULL,
    enforced_by TEXT NOT NULL,
    last_confirmed_at INTEGER,
    last_matched_at INTEGER
);
";

/// Schema V18: context packs delivered when a task is assigned.
pub(crate) const V18: &str = r"
CREATE TABLE context_snapshots (
    id INTEGER PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    pack TEXT NOT NULL,
    delivered_at INTEGER NOT NULL
);
CREATE INDEX context_snapshots_task_delivered ON context_snapshots (task_id, delivered_at);
";

/// Schema V19: stored work reports and project-feed entries.
pub(crate) const V19: &str = r"
CREATE TABLE reports (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    task_id TEXT,
    created_at INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE INDEX reports_project_created ON reports (project_id, created_at, id);
CREATE INDEX reports_task_created ON reports (task_id, created_at, id);

CREATE TABLE feed_entries (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE INDEX feed_entries_project_at ON feed_entries (project_id, at, id);
";

/// Schema V20: per-project autonomy policy and run state.
pub(crate) const V20: &str = r"
CREATE TABLE project_autonomy (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    payload TEXT NOT NULL
);
";

/// Schema V21: secret metadata and an empty injection-audit table.
pub(crate) const V21: &str = r"
CREATE TABLE secrets (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    scope_kind TEXT NOT NULL,
    scope_repo TEXT NOT NULL,
    env TEXT NOT NULL,
    name TEXT NOT NULL,
    payload TEXT NOT NULL,
    UNIQUE (project_id, scope_kind, scope_repo, env, name)
);
CREATE INDEX secrets_project_name_env ON secrets (project_id, name, env);

CREATE TABLE secret_uses (
    id TEXT PRIMARY KEY NOT NULL,
    secret_id TEXT NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    payload TEXT NOT NULL
);
CREATE INDEX secret_uses_project ON secret_uses (project_id);
";

/// Schema V22: settings changesets stored as JSON payloads.
pub(crate) const V22: &str = r"
CREATE TABLE changesets (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    open INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE INDEX changesets_project_open_created ON changesets (project_id, open, created_at);
";

/// Schema V23: onboarding findings stored as JSON payloads keyed by changeset.
pub(crate) const V23: &str = r"
CREATE TABLE onboarding_findings (
    changeset_id TEXT PRIMARY KEY REFERENCES changesets(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE INDEX onboarding_findings_project ON onboarding_findings (project_id);
";

/// Schema V24: worker questions to the coordinator.
pub(crate) const V24: &str = r"
CREATE TABLE questions (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    asker_id TEXT NOT NULL,
    task_id TEXT,
    status TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    answered_at INTEGER,
    payload TEXT NOT NULL
);
CREATE INDEX questions_project_status_created ON questions (project_id, status, created_at);
CREATE INDEX questions_asker_status ON questions (asker_id, status);
CREATE INDEX questions_project_fingerprint ON questions (project_id, fingerprint);
";

/// Schema V25: MCP servers, skills and per-task skill attachments.
pub(crate) const V25: &str = include_str!("migrations/v25.sql");

/// Schema V26: token usage ledger, standing budgets and announced warning levels.
pub(crate) const V26: &str = include_str!("migrations/v26.sql");

/// Schema V27: task reviewer records.
pub(crate) const V27: &str = include_str!("migrations/v27.sql");

/// Schema V28: repo tags on module summaries and search chunks.
pub(crate) const V28: &str = include_str!("migrations/v28.sql");

/// Schema V29: per-run command output byte counters.
pub(crate) const V29: &str = include_str!("migrations/v29.sql");

/// Schema V30: merge-queue entries.
pub(crate) const V30: &str = include_str!("migrations/v30.sql");

/// Schema V31: secret source and secret-use task/outcome in JSON payloads.
pub(crate) const V31: &str = include_str!("migrations/v31.sql");

/// Schema V32: forge links.
pub(crate) const V32: &str = include_str!("migrations/v32.sql");

/// Schema V33: paired remote clients and remote audit rows.
pub(crate) const V33: &str = include_str!("migrations/v33.sql");

/// Schema V34: per-project forge settings as JSON.
pub(crate) const V34: &str = include_str!("migrations/v34.sql");

/// Schema V35: notification event switches.
pub(crate) const V35: &str = include_str!("migrations/v35.sql");

/// Schema V36: imported project templates.
pub(crate) const V36: &str = include_str!("migrations/v36.sql");

/// Schema V37: unfinished chunked uploads.
pub(crate) const V37: &str = include_str!("migrations/v37.sql");

/// Schema V38: Preview screenshots and settings.
pub(crate) const V38: &str = include_str!("migrations/v38.sql");

/// Schema V39: self-update settings.
pub(crate) const V39: &str = include_str!("migrations/v39.sql");

/// Schema V40: agent session policy.
pub(crate) const V40: &str = include_str!("migrations/v40.sql");

/// Schema V41: prompts queued behind a running turn.
pub(crate) const V41: &str = include_str!("migrations/v41.sql");

/// Schema V42: coordinator rule decisions grouped into undoable batches.
pub(crate) const V42: &str = include_str!("migrations/v42.sql");

/// Schema V43: the user's budget for build output in agent worktrees.
pub(crate) const V43: &str = include_str!("migrations/v43.sql");

/// Schema V44: command runs without a result, kept over a daemon restart.
pub(crate) const V44: &str = include_str!("migrations/v44.sql");

/// Schema V45: the agents waiting for each question.
pub(crate) const V45: &str = include_str!("migrations/v45.sql");

/// Schema V46: what past runs of a command cost, for the light lane.
pub(crate) const V46: &str = include_str!("migrations/v46.sql");

/// Latest schema version supported by this build.
pub const LATEST: u32 = 46;

/// Alias of [`LATEST`] for daemon / backup naming.
pub const SCHEMA_VERSION: u32 = LATEST;

/// SQL text for every shipped version, in order (for pinned-hash and fixture tests).
#[must_use]
pub fn version_sql() -> &'static [(&'static str, &'static str)] {
    &[
        ("V1", V1),
        ("V2", V2),
        ("V3", V3),
        ("V4", V4),
        ("V5", V5),
        ("V6", V6),
        ("V7", V7),
        ("V8", V8),
        ("V9", V9),
        ("V10", V10),
        ("V11", V11),
        ("V12", V12),
        ("V13", V13),
        ("V14", V14),
        ("V15", V15),
        ("V16", V16),
        ("V17", V17),
        ("V18", V18),
        ("V19", V19),
        ("V20", V20),
        ("V21", V21),
        ("V22", V22),
        ("V23", V23),
        ("V24", V24),
        ("V25", V25),
        ("V26", V26),
        ("V27", V27),
        ("V28", V28),
        ("V29", V29),
        ("V30", V30),
        ("V31", V31),
        ("V32", V32),
        ("V33", V33),
        ("V34", V34),
        ("V35", V35),
        ("V36", V36),
        ("V37", V37),
        ("V38", V38),
        ("V39", V39),
        ("V40", V40),
        ("V41", V41),
        ("V42", V42),
        ("V43", V43),
        ("V44", V44),
        ("V45", V45),
        ("V46", V46),
    ]
}

/// Applies pending migrations in order; each version runs in its own transaction.
pub(crate) fn to_latest(conn: &mut Connection) -> Result<(), StoreError> {
    to_version(conn, LATEST)
}

/// Applies migrations up to `target` (inclusive). Used by fixture generation.
pub(crate) fn to_version(conn: &mut Connection, target: u32) -> Result<(), StoreError> {
    let current: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > LATEST {
        return Err(StoreError::SchemaTooNew {
            found: current,
            supported: LATEST,
        });
    }
    if target > LATEST {
        return Err(StoreError::Internal(format!(
            "migration target {target} exceeds LATEST {LATEST}"
        )));
    }
    let steps: &[(u32, &str)] = &[
        (1, V1),
        (2, V2),
        (3, V3),
        (4, V4),
        (5, V5),
        (6, V6),
        (7, V7),
        (8, V8),
        (9, V9),
        (10, V10),
        (11, V11),
        (12, V12),
        (13, V13),
        (14, V14),
        (15, V15),
        (16, V16),
        (17, V17),
        (18, V18),
        (19, V19),
        (20, V20),
        (21, V21),
        (22, V22),
        (23, V23),
        (24, V24),
        (25, V25),
        (26, V26),
        (27, V27),
        (28, V28),
        (29, V29),
        (30, V30),
        (31, V31),
        (32, V32),
        (33, V33),
        (34, V34),
        (35, V35),
        (36, V36),
        (37, V37),
        (38, V38),
        (39, V39),
        (40, V40),
        (41, V41),
        (42, V42),
        (43, V43),
        (44, V44),
        (45, V45),
        (46, V46),
    ];
    for &(version, sql) in steps {
        if version > target {
            break;
        }
        if current < version {
            run_version(conn, version, sql)?;
        }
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

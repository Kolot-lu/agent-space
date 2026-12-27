-- Generated schema fixture. Do not edit by hand unless reviewing.
CREATE TABLE account_usage (
    provider TEXT PRIMARY KEY NOT NULL,
    observed_at TEXT NOT NULL,
    snapshot TEXT NOT NULL
);
CREATE TABLE agent_events (
    agent_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    at_nanos INTEGER NOT NULL,
    kind_json TEXT NOT NULL,
    PRIMARY KEY (agent_id, seq)
);
CREATE TABLE agents (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    name TEXT NOT NULL,
    payload TEXT NOT NULL, workspace_kind TEXT,
    UNIQUE (project_id, name)
);
CREATE TABLE attachments (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    mime TEXT NOT NULL,
    size INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE TABLE budget_warnings (
    budget_id TEXT NOT NULL REFERENCES token_budgets(id) ON DELETE CASCADE,
    period_start INTEGER NOT NULL,
    level TEXT NOT NULL,
    PRIMARY KEY (budget_id, period_start)
);
CREATE TABLE changesets (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    open INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE TABLE code_files (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    repo_id TEXT NOT NULL,
    path TEXT NOT NULL,
    blob TEXT NOT NULL,
    language TEXT NOT NULL,
    refs_json TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (project_id, repo_id, path)
);
CREATE TABLE code_symbols (
    project_id TEXT NOT NULL,
    repo_id TEXT NOT NULL,
    path TEXT NOT NULL,
    qualified TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    line_start INTEGER NOT NULL,
    line_end INTEGER NOT NULL,
    signature TEXT NOT NULL,
    doc TEXT,
    body TEXT NOT NULL,
    rank REAL NOT NULL,
    PRIMARY KEY (project_id, repo_id, path, qualified),
    FOREIGN KEY (project_id, repo_id, path)
        REFERENCES code_files (project_id, repo_id, path) ON DELETE CASCADE
);
CREATE TABLE command_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    signature TEXT NOT NULL,
    at INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    peak_rss_bytes INTEGER,
    succeeded INTEGER NOT NULL
);
CREATE TABLE command_journal (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    queued_at INTEGER NOT NULL,
    run TEXT NOT NULL
);
CREATE TABLE command_output_bytes (
    run_id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    agent_id TEXT,
    at INTEGER NOT NULL,
    raw_bytes INTEGER NOT NULL DEFAULT 0,
    delivered_bytes INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE context_snapshots (
    id INTEGER PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    pack TEXT NOT NULL,
    delivered_at INTEGER NOT NULL
);
CREATE TABLE feed_entries (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE TABLE forge_links (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    task_id TEXT NOT NULL,
    repo_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    detail TEXT NOT NULL,
    number INTEGER NOT NULL,
    url TEXT NOT NULL,
    state TEXT NOT NULL,
    ci TEXT NOT NULL,
    blocked TEXT,
    synced_at INTEGER NOT NULL,
    cursor TEXT
);
CREATE TABLE limit_timers (
    provider TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    resets_at TEXT,
    next_check_at TEXT NOT NULL,
    attempt INTEGER NOT NULL,
    agents TEXT NOT NULL
);
CREATE TABLE mcp_servers (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    payload TEXT NOT NULL,
    UNIQUE (project_id, name)
);
CREATE TABLE memory_records (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    status TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    tags TEXT NOT NULL,
    links TEXT NOT NULL,
    author TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    supersedes TEXT,
    superseded_by TEXT
);
CREATE TABLE merge_entries (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    task_id TEXT NOT NULL,
    repo_id TEXT NOT NULL,
    repo_name TEXT NOT NULL,
    branch TEXT NOT NULL,
    target TEXT NOT NULL,
    step TEXT NOT NULL,
    attempts INTEGER NOT NULL,
    queued_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE messages (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    recipient_agent_id TEXT,
    created_at_nanos INTEGER NOT NULL,
    read_at_nanos INTEGER,
    payload TEXT NOT NULL
, attachments TEXT NOT NULL DEFAULT '[]');
CREATE TABLE "module_summaries" (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    repo_id TEXT NOT NULL,
    path TEXT NOT NULL,
    text TEXT NOT NULL,
    source_hash TEXT NOT NULL,
    generated_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, repo_id, path)
);
CREATE TABLE onboarding_findings (
    changeset_id TEXT PRIMARY KEY REFERENCES changesets(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE TABLE paired_clients (
    client_key TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    permission TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    last_seen INTEGER,
    revoked_at INTEGER
);
CREATE TABLE permission_requests (
    id TEXT PRIMARY KEY NOT NULL,
    agent_id TEXT NOT NULL,
    created_at_nanos INTEGER NOT NULL,
    is_pending INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE TABLE plan_edges (
    project_id TEXT NOT NULL,
    from_id TEXT NOT NULL,
    to_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    PRIMARY KEY (project_id, from_id, to_id, kind),
    FOREIGN KEY (from_id) REFERENCES plan_nodes(id) ON DELETE CASCADE,
    FOREIGN KEY (to_id) REFERENCES plan_nodes(id) ON DELETE CASCADE
);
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
CREATE TABLE plan_phases (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    number INTEGER NOT NULL,
    payload TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
CREATE TABLE preview_screenshots (
    attachment_id TEXT PRIMARY KEY NOT NULL REFERENCES attachments (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    port INTEGER NOT NULL,
    path TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE TABLE preview_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    browser_path TEXT
);
CREATE TABLE project_autonomy (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    payload TEXT NOT NULL
);
CREATE TABLE project_identity_undo (
    project_id TEXT PRIMARY KEY NOT NULL,
    identity TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
CREATE TABLE projects (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    created_at_nanos INTEGER NOT NULL
, repos_json TEXT NOT NULL DEFAULT '[]', root TEXT NOT NULL DEFAULT '', description TEXT, icon_kind TEXT NOT NULL DEFAULT 'monogram', icon_value TEXT, icon_color TEXT, isolation TEXT NOT NULL DEFAULT 'worktrees', coordinator_can_edit_identity INTEGER NOT NULL DEFAULT 1, storage_path TEXT NULL, forge_json TEXT);
CREATE TABLE provider_model_catalog (
    provider TEXT PRIMARY KEY NOT NULL,
    provider_version TEXT,
    discovered_at TEXT NOT NULL,
    models TEXT NOT NULL
);
CREATE TABLE question_asks (
    question_id TEXT NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    task_id TEXT,
    group_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    delivered_at INTEGER,
    PRIMARY KEY (question_id, agent_id)
);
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
CREATE TABLE queued_prompts (
    id TEXT PRIMARY KEY NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    created_at_nanos INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE TABLE remote_audit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    client_key TEXT NOT NULL,
    client_name TEXT NOT NULL,
    command TEXT NOT NULL,
    at INTEGER NOT NULL,
    outcome TEXT NOT NULL
);
CREATE TABLE reports (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    task_id TEXT,
    created_at INTEGER NOT NULL,
    payload TEXT NOT NULL
);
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
CREATE TABLE rule_review_batches (
    batch_id TEXT NOT NULL,
    record_id TEXT NOT NULL REFERENCES memory_records (id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    approved INTEGER NOT NULL,
    decided_at_nanos INTEGER NOT NULL,
    undone INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (batch_id, record_id)
);
CREATE TABLE search_chunks (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    kind TEXT NOT NULL,
    source TEXT NOT NULL,
    path TEXT,
    title TEXT NOT NULL,
    text TEXT NOT NULL, repo_id TEXT,
    PRIMARY KEY (project_id, key)
);
CREATE VIRTUAL TABLE search_chunks_fts USING fts5(
    title,
    text,
    content='search_chunks',
    content_rowid='rowid',
    tokenize='unicode61 remove_diacritics 2'
);
CREATE TABLE secret_uses (
    id TEXT PRIMARY KEY NOT NULL,
    secret_id TEXT NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    payload TEXT NOT NULL
);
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
CREATE TABLE settings_backup_keep_daily (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    keep_daily INTEGER NOT NULL
);
CREATE TABLE settings_build_budget (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    bytes INTEGER NOT NULL
);
CREATE TABLE settings_command_limits (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    heavy_cap INTEGER NOT NULL,
    min_ram_available_percent INTEGER NOT NULL,
    max_cpu_percent INTEGER NOT NULL,
    act_ram_percent INTEGER NOT NULL,
    memory_policy TEXT NOT NULL
);
CREATE TABLE settings_global (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    coordinator_provider TEXT NOT NULL,
    coordinator_model TEXT NOT NULL,
    coordinator_reasoning_effort TEXT,
    worker_provider TEXT NOT NULL,
    worker_model TEXT NOT NULL,
    worker_reasoning_effort TEXT
);
CREATE TABLE settings_last_used (
    project_id TEXT PRIMARY KEY NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    reasoning_effort TEXT,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
CREATE TABLE settings_notify (
    kind TEXT PRIMARY KEY NOT NULL,
    enabled INTEGER NOT NULL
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
CREATE TABLE settings_provider_binary (
    provider TEXT PRIMARY KEY NOT NULL,
    path TEXT NOT NULL
);
CREATE TABLE settings_resources (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    payload TEXT NOT NULL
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
CREATE TABLE settings_session_policy (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    payload TEXT NOT NULL
);
CREATE TABLE skills (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    payload TEXT NOT NULL
);
CREATE TABLE storage_marks (
    project_id TEXT NOT NULL,
    rel_path TEXT NOT NULL,
    auto_since TEXT,
    approval_requested_by TEXT,
    PRIMARY KEY (project_id, rel_path),
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);
CREATE TABLE task_reviews (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    author TEXT NOT NULL,
    state TEXT NOT NULL,
    payload TEXT NOT NULL,
    requested_at INTEGER NOT NULL,
    finished_at INTEGER
);
CREATE TABLE task_skills (
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    skill_id TEXT NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (task_id, skill_id)
);
CREATE TABLE tasks (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    payload TEXT NOT NULL
);
CREATE TABLE templates (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    source_location TEXT NOT NULL,
    source_subpath TEXT,
    imported_at INTEGER NOT NULL,
    body TEXT NOT NULL
);
CREATE TABLE token_budgets (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    payload TEXT NOT NULL
);
CREATE TABLE update_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    check_enabled INTEGER NOT NULL DEFAULT 1,
    install TEXT NOT NULL DEFAULT 'when_idle',
    skipped_version TEXT,
    last_check_at INTEGER
);
CREATE TABLE uploads (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    mime TEXT NOT NULL,
    size INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    received INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE usage_entries (
    at INTEGER NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    task_id TEXT,
    role TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    input INTEGER NOT NULL,
    output INTEGER NOT NULL,
    cache_read INTEGER NOT NULL,
    cache_write INTEGER NOT NULL
);
CREATE TABLE vector_keys (
    model TEXT NOT NULL,
    dim INTEGER NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    chunk_key TEXT NOT NULL,
    vec_rowid INTEGER NOT NULL,
    PRIMARY KEY (model, project_id, chunk_key)
);
CREATE INDEX attachments_project_sha256 ON attachments (project_id, sha256);
CREATE INDEX changesets_project_open_created ON changesets (project_id, open, created_at);
CREATE INDEX code_symbols_project_rank ON code_symbols (project_id, rank DESC);
CREATE INDEX command_history_at ON command_history (at);
CREATE INDEX command_history_command ON command_history (project_id, signature, id);
CREATE INDEX command_output_bytes_project_at ON command_output_bytes (project_id, at);
CREATE INDEX context_snapshots_task_delivered ON context_snapshots (task_id, delivered_at);
CREATE INDEX feed_entries_project_at ON feed_entries (project_id, at, id);
CREATE INDEX forge_links_project ON forge_links (project_id);
CREATE INDEX forge_links_project_repo_kind_number ON forge_links (project_id, repo_id, kind, number);
CREATE INDEX forge_links_task ON forge_links (task_id);
CREATE INDEX mcp_servers_project ON mcp_servers (project_id);
CREATE INDEX memory_records_project_created ON memory_records (project_id, created_at);
CREATE INDEX merge_entries_project_repo_queued ON merge_entries (project_id, repo_id, queued_at);
CREATE INDEX onboarding_findings_project ON onboarding_findings (project_id);
CREATE INDEX plan_nodes_project_parent_ord ON plan_nodes (project_id, parent_id, ord);
CREATE INDEX plan_phases_project_number ON plan_phases (project_id, number);
CREATE INDEX preview_screenshots_agent_created ON preview_screenshots (agent_id, created_at);
CREATE INDEX question_asks_agent ON question_asks (agent_id);
CREATE INDEX question_asks_group ON question_asks (group_id);
CREATE INDEX question_asks_undelivered ON question_asks (project_id) WHERE delivered_at IS NULL;
CREATE INDEX questions_asker_status ON questions (asker_id, status);
CREATE INDEX questions_project_fingerprint ON questions (project_id, fingerprint);
CREATE INDEX questions_project_status_created ON questions (project_id, status, created_at);
CREATE INDEX queued_prompts_agent_created ON queued_prompts (agent_id, created_at_nanos);
CREATE INDEX remote_audit_at ON remote_audit (at);
CREATE INDEX remote_audit_client ON remote_audit (client_key, at);
CREATE INDEX reports_project_created ON reports (project_id, created_at, id);
CREATE INDEX reports_task_created ON reports (task_id, created_at, id);
CREATE INDEX rule_review_batches_project_time ON rule_review_batches (project_id, decided_at_nanos);
CREATE INDEX secret_uses_project ON secret_uses (project_id);
CREATE INDEX secret_uses_project_secret ON secret_uses (project_id, secret_id);
CREATE INDEX secrets_project_name_env ON secrets (project_id, name, env);
CREATE UNIQUE INDEX skills_global_name ON skills (name) WHERE project_id IS NULL;
CREATE INDEX skills_project ON skills (project_id);
CREATE UNIQUE INDEX skills_project_name ON skills (project_id, name) WHERE project_id IS NOT NULL;
CREATE INDEX task_reviews_project_state_requested ON task_reviews (project_id, state, requested_at);
CREATE INDEX task_skills_task_pos ON task_skills (task_id, position);
CREATE INDEX token_budgets_project ON token_budgets (project_id);
CREATE INDEX uploads_project_sha256 ON uploads (project_id, sha256, size);
CREATE INDEX uploads_updated_at ON uploads (updated_at);
CREATE INDEX usage_entries_project_at ON usage_entries (project_id, at);
CREATE INDEX usage_entries_task ON usage_entries (task_id);
CREATE TRIGGER search_chunks_ad AFTER DELETE ON search_chunks BEGIN
    INSERT INTO search_chunks_fts(search_chunks_fts, rowid, title, text)
    VALUES ('delete', old.rowid, old.title, old.text);
END;
CREATE TRIGGER search_chunks_ai AFTER INSERT ON search_chunks BEGIN
    INSERT INTO search_chunks_fts(rowid, title, text)
    VALUES (new.rowid, new.title, new.text);
END;
CREATE TRIGGER search_chunks_au AFTER UPDATE ON search_chunks BEGIN
    INSERT INTO search_chunks_fts(search_chunks_fts, rowid, title, text)
    VALUES ('delete', old.rowid, old.title, old.text);
    INSERT INTO search_chunks_fts(rowid, title, text)
    VALUES (new.rowid, new.title, new.text);
END;
INSERT INTO "projects" ("id", "name", "created_at_nanos", "repos_json", "root", "description", "icon_kind", "icon_value", "icon_color", "isolation", "coordinator_can_edit_identity", "storage_path", "forge_json") VALUES ('11111111-1111-4111-8111-111111111111', 'Fixture', 0, '[{"id":"44444444-4444-4444-8444-444444444444","project_id":"11111111-1111-4111-8111-111111111111","name":"main","path":"__FIXTURE_ROOT_JSON__","default_branch":"main","remote":null,"roles":[],"primary":false,"merge_checks":[],"readers":[],"denied":[]}]', '__FIXTURE_ROOT__', NULL, 'monogram', NULL, NULL, 'worktrees', 1, NULL, NULL);
INSERT INTO "account_usage" ("provider", "observed_at", "snapshot") VALUES ('claude', '0', '{"provider":"claude","source":"acp_quota","observed_at":[1970,1,0,0,0,0,0,0,0],"pools":[{"id":"plan","label":"Plan usage","state":"available","description":null,"scope":null,"meters":[{"id":"five_hour","label":"5-hour limit","kind":"window_5h","window":"PT5H","used_percent":62.0,"resets_at":null,"status":"ok"}]}]}');
INSERT INTO "agent_events" ("agent_id", "seq", "at_nanos", "kind_json") VALUES ('22222222-2222-4222-8222-222222222222', 1, 0, '{"type":"status_changed","status":{"type":"created"}}');
INSERT INTO "agents" ("id", "project_id", "name", "payload", "workspace_kind") VALUES ('22222222-2222-4222-8222-222222222222', '11111111-1111-4111-8111-111111111111', 'idle-agent', '{"id":"22222222-2222-4222-8222-222222222222","project_id":"11111111-1111-4111-8111-111111111111","name":"idle-agent","role":"core","kind":"worker","model":{"provider":"claude","model":"opus","reasoning_effort":null},"permission_mode":"manual","status":{"type":"created"},"session_id":null,"workspace":null,"token_usage":{"input":0,"output":0,"cache_read":0,"cache_write":0}}', 'worktree');
INSERT INTO "agents" ("id", "project_id", "name", "payload", "workspace_kind") VALUES ('33333333-3333-4333-8333-333333333333', '11111111-1111-4111-8111-111111111111', 'run-agent', '{"id":"33333333-3333-4333-8333-333333333333","project_id":"11111111-1111-4111-8111-111111111111","name":"run-agent","role":"core","kind":"worker","model":{"provider":"claude","model":"opus","reasoning_effort":null},"permission_mode":"manual","status":{"type":"running"},"session_id":null,"workspace":null,"token_usage":{"input":0,"output":0,"cache_read":0,"cache_write":0}}', 'worktree');
INSERT INTO "context_snapshots" ("id", "task_id", "agent_id", "pack", "delivered_at") VALUES (1, '55555555-5555-4555-8555-555555555501', '22222222-2222-4222-8222-222222222222', '{"task":"55555555-5555-4555-8555-555555555501","budget":4000,"tokens":0,"sections":[],"notes":[],"built_at":[1970,1,0,0,0,0,0,0,0]}', 0);
INSERT INTO "memory_records" ("id", "project_id", "kind", "status", "title", "body", "tags", "links", "author", "created_at", "supersedes", "superseded_by") VALUES ('88888888-8888-4888-8888-888888888888', '11111111-1111-4111-8111-111111111111', 'fact', 'active', 'Fixture fact', 'Stored fixture body', '["core"]', '[{"type":"path","path":"crates/kas-store"}]', '{"type":"user"}', 0, NULL, NULL);
INSERT INTO "messages" ("id", "project_id", "recipient_agent_id", "created_at_nanos", "read_at_nanos", "payload", "attachments") VALUES ('66666666-6666-4666-8666-666666666666', '11111111-1111-4111-8111-111111111111', '22222222-2222-4222-8222-222222222222', 0, NULL, '{"id":"66666666-6666-4666-8666-666666666666","project_id":"11111111-1111-4111-8111-111111111111","from":{"type":"user"},"to":{"type":"agent","id":"22222222-2222-4222-8222-222222222222"},"kind":"note","subject":"subject","body":"hello","reply_to":null,"created_at":[1970,1,0,0,0,0,0,0,0],"read_at":null,"attachments":[]}', '[]');
INSERT INTO "module_summaries" ("project_id", "repo_id", "path", "text", "source_hash", "generated_at") VALUES ('11111111-1111-4111-8111-111111111111', '44444444-4444-4444-8444-444444444444', '', 'Fixture overview', 'tree', 0);
INSERT INTO "permission_requests" ("id", "agent_id", "created_at_nanos", "is_pending", "payload") VALUES ('77777777-7777-4777-8777-777777777777', '33333333-3333-4333-8333-333333333333', 0, 1, '{"id":"77777777-7777-4777-8777-777777777777","agent_id":"33333333-3333-4333-8333-333333333333","tool_title":"Edit","description":"write","options":[{"id":"allow-once","label":"Allow once","kind":"allow_once"},{"id":"reject","label":"Reject","kind":"reject_once"}],"status":{"type":"pending"},"created_at":[1970,1,0,0,0,0,0,0,0]}');
INSERT INTO "search_chunks" ("project_id", "key", "kind", "source", "path", "title", "text", "repo_id") VALUES ('11111111-1111-4111-8111-111111111111', 'rec:88888888-8888-4888-8888-888888888888', 'fact', '{"type":"record","id":"88888888-8888-4888-8888-888888888888"}', NULL, 'Fixture fact', 'Stored fixture body', NULL);
INSERT INTO "settings_backup_keep_daily" ("id", "keep_daily") VALUES (1, 7);
INSERT INTO "settings_command_limits" ("id", "heavy_cap", "min_ram_available_percent", "max_cpu_percent", "act_ram_percent", "memory_policy") VALUES (1, 2, 15, 90, 95, 'ask');
INSERT INTO "settings_global" ("id", "coordinator_provider", "coordinator_model", "coordinator_reasoning_effort", "worker_provider", "worker_model", "worker_reasoning_effort") VALUES (1, 'claude', 'opus', NULL, 'claude', 'sonnet', NULL);
INSERT INTO "tasks" ("id", "project_id", "payload") VALUES ('55555555-5555-4555-8555-555555555501', '11111111-1111-4111-8111-111111111111', '{"id":"55555555-5555-4555-8555-555555555501","project_id":"11111111-1111-4111-8111-111111111111","phase_id":null,"title":"Todo","spec":{"description":"","steps":[],"files":[],"acceptance":[]},"role":"core","status":{"type":"todo"},"assignee":null,"depends_on":[],"time_active":{"secs":0,"nanos":0},"summary":null,"nodes":[],"estimate":null,"started_at":null,"finished_at":null,"import_source":null}');
INSERT INTO "tasks" ("id", "project_id", "payload") VALUES ('55555555-5555-4555-8555-555555555502', '11111111-1111-4111-8111-111111111111', '{"id":"55555555-5555-4555-8555-555555555502","project_id":"11111111-1111-4111-8111-111111111111","phase_id":null,"title":"In progress","spec":{"description":"","steps":[],"files":[],"acceptance":[]},"role":"core","status":{"type":"in_progress"},"assignee":null,"depends_on":[],"time_active":{"secs":0,"nanos":0},"summary":null,"nodes":[],"estimate":null,"started_at":null,"finished_at":null,"import_source":null}');
INSERT INTO "tasks" ("id", "project_id", "payload") VALUES ('55555555-5555-4555-8555-555555555503', '11111111-1111-4111-8111-111111111111', '{"id":"55555555-5555-4555-8555-555555555503","project_id":"11111111-1111-4111-8111-111111111111","phase_id":null,"title":"Review","spec":{"description":"","steps":[],"files":[],"acceptance":[]},"role":"core","status":{"type":"review"},"assignee":null,"depends_on":[],"time_active":{"secs":0,"nanos":0},"summary":null,"nodes":[],"estimate":null,"started_at":null,"finished_at":null,"import_source":null}');
INSERT INTO "tasks" ("id", "project_id", "payload") VALUES ('55555555-5555-4555-8555-555555555504', '11111111-1111-4111-8111-111111111111', '{"id":"55555555-5555-4555-8555-555555555504","project_id":"11111111-1111-4111-8111-111111111111","phase_id":null,"title":"Done","spec":{"description":"","steps":[],"files":[],"acceptance":[]},"role":"core","status":{"type":"done"},"assignee":null,"depends_on":[],"time_active":{"secs":0,"nanos":0},"summary":null,"nodes":[],"estimate":null,"started_at":null,"finished_at":null,"import_source":null}');
INSERT INTO "tasks" ("id", "project_id", "payload") VALUES ('55555555-5555-4555-8555-555555555505', '11111111-1111-4111-8111-111111111111', '{"id":"55555555-5555-4555-8555-555555555505","project_id":"11111111-1111-4111-8111-111111111111","phase_id":null,"title":"Blocked","spec":{"description":"","steps":[],"files":[],"acceptance":[]},"role":"core","status":{"type":"blocked","resume_to":"todo"},"assignee":null,"depends_on":[],"time_active":{"secs":0,"nanos":0},"summary":null,"nodes":[],"estimate":null,"started_at":null,"finished_at":null,"import_source":null}');
INSERT INTO "update_settings" ("id", "check_enabled", "install", "skipped_version", "last_check_at") VALUES (1, 1, 'when_idle', '1.2.0', 1798000000);

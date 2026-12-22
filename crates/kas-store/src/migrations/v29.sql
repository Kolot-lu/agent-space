-- Per-run command output byte counters (raw printed vs delivered to agents).
CREATE TABLE command_output_bytes (
    run_id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    agent_id TEXT,
    at INTEGER NOT NULL,
    raw_bytes INTEGER NOT NULL DEFAULT 0,
    delivered_bytes INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX command_output_bytes_project_at ON command_output_bytes (project_id, at);

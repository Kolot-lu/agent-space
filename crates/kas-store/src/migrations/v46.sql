CREATE TABLE command_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    signature TEXT NOT NULL,
    at INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    peak_rss_bytes INTEGER,
    succeeded INTEGER NOT NULL
);
CREATE INDEX command_history_command ON command_history (project_id, signature, id);
CREATE INDEX command_history_at ON command_history (at);

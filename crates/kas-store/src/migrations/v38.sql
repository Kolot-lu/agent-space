-- Preview screenshots linked to the agent whose server was captured, and the Preview settings row.
CREATE TABLE preview_screenshots (
    attachment_id TEXT PRIMARY KEY NOT NULL REFERENCES attachments (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    port INTEGER NOT NULL,
    path TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX preview_screenshots_agent_created ON preview_screenshots (agent_id, created_at);
CREATE TABLE preview_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    browser_path TEXT
);

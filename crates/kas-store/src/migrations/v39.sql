-- Self-update settings: one row with the check and install preferences, the version to skip
-- and the time of the last completed check.
CREATE TABLE update_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    check_enabled INTEGER NOT NULL DEFAULT 1,
    install TEXT NOT NULL DEFAULT 'when_idle',
    skipped_version TEXT,
    last_check_at INTEGER
);

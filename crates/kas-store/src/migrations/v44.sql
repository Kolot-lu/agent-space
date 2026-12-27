CREATE TABLE command_journal (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    queued_at INTEGER NOT NULL,
    run TEXT NOT NULL
);

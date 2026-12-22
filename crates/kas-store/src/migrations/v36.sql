-- Imported project templates. Starter templates ship with the app and are never stored.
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

-- Unfinished chunked uploads. The bytes live in a part file next to the attachment store.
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
CREATE INDEX uploads_project_sha256 ON uploads (project_id, sha256, size);
CREATE INDEX uploads_updated_at ON uploads (updated_at);

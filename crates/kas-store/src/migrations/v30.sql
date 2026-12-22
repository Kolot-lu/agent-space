-- Merge-queue entries: one row per approved checkout waiting to merge.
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
CREATE INDEX merge_entries_project_repo_queued ON merge_entries (project_id, repo_id, queued_at);

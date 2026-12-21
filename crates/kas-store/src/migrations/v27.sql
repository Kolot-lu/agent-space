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
CREATE INDEX task_reviews_project_state_requested ON task_reviews (project_id, state, requested_at);

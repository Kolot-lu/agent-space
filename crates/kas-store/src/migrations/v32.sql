-- Forge links: tasks tied to GitHub / GitLab issues, pull requests, threads and CI failures.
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
CREATE INDEX forge_links_project ON forge_links (project_id);
CREATE INDEX forge_links_task ON forge_links (task_id);
CREATE INDEX forge_links_project_repo_kind_number ON forge_links (project_id, repo_id, kind, number);

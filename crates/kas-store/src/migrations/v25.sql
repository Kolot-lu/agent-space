CREATE TABLE mcp_servers (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    payload TEXT NOT NULL,
    UNIQUE (project_id, name)
);
CREATE INDEX mcp_servers_project ON mcp_servers (project_id);

CREATE TABLE skills (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    payload TEXT NOT NULL
);
CREATE UNIQUE INDEX skills_project_name ON skills (project_id, name) WHERE project_id IS NOT NULL;
CREATE UNIQUE INDEX skills_global_name ON skills (name) WHERE project_id IS NULL;
CREATE INDEX skills_project ON skills (project_id);

CREATE TABLE task_skills (
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    skill_id TEXT NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (task_id, skill_id)
);
CREATE INDEX task_skills_task_pos ON task_skills (task_id, position);

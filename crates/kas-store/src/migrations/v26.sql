CREATE TABLE usage_entries (
    at INTEGER NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    task_id TEXT,
    role TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    input INTEGER NOT NULL,
    output INTEGER NOT NULL,
    cache_read INTEGER NOT NULL,
    cache_write INTEGER NOT NULL
);
CREATE INDEX usage_entries_project_at ON usage_entries (project_id, at);
CREATE INDEX usage_entries_task ON usage_entries (task_id);

CREATE TABLE token_budgets (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    payload TEXT NOT NULL
);
CREATE INDEX token_budgets_project ON token_budgets (project_id);

CREATE TABLE budget_warnings (
    budget_id TEXT NOT NULL REFERENCES token_budgets(id) ON DELETE CASCADE,
    period_start INTEGER NOT NULL,
    level TEXT NOT NULL,
    PRIMARY KEY (budget_id, period_start)
);

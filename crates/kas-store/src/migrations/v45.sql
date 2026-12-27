CREATE TABLE question_asks (
    question_id TEXT NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    task_id TEXT,
    group_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    delivered_at INTEGER,
    PRIMARY KEY (question_id, agent_id)
);
CREATE INDEX question_asks_agent ON question_asks (agent_id);
CREATE INDEX question_asks_group ON question_asks (group_id);
CREATE INDEX question_asks_undelivered ON question_asks (project_id) WHERE delivered_at IS NULL;
INSERT INTO question_asks
    (question_id, project_id, agent_id, task_id, group_id, position, delivered_at)
SELECT id, project_id, asker_id, task_id, id, 0, NULL
FROM questions WHERE status IN ('open', 'escalated');

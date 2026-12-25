-- Coordinator rule decisions grouped by review call, so one action can undo a whole batch.
CREATE TABLE rule_review_batches (
    batch_id TEXT NOT NULL,
    record_id TEXT NOT NULL REFERENCES memory_records (id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    approved INTEGER NOT NULL,
    decided_at_nanos INTEGER NOT NULL,
    undone INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (batch_id, record_id)
);
CREATE INDEX rule_review_batches_project_time ON rule_review_batches (project_id, decided_at_nanos);

-- Messages sent to an agent while its turn runs, delivered as the next prompt.
CREATE TABLE queued_prompts (
    id TEXT PRIMARY KEY NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    created_at_nanos INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE INDEX queued_prompts_agent_created ON queued_prompts (agent_id, created_at_nanos);

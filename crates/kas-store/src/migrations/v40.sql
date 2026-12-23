-- Agent session policy: one row with the idle timeouts, the task-done switch and the
-- live-session cap as JSON.
CREATE TABLE settings_session_policy (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    payload TEXT NOT NULL
);

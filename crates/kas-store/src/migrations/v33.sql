-- Remote devices: paired clients and the audit trail of their commands.
CREATE TABLE paired_clients (
    client_key TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    permission TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    last_seen INTEGER,
    revoked_at INTEGER
);
CREATE TABLE remote_audit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    client_key TEXT NOT NULL,
    client_name TEXT NOT NULL,
    command TEXT NOT NULL,
    at INTEGER NOT NULL,
    outcome TEXT NOT NULL
);
CREATE INDEX remote_audit_at ON remote_audit (at);
CREATE INDEX remote_audit_client ON remote_audit (client_key, at);

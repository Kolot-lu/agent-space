CREATE TABLE memory_records (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    status TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    tags TEXT NOT NULL,
    links TEXT NOT NULL,
    author TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    supersedes TEXT,
    superseded_by TEXT
);
CREATE INDEX memory_records_project_created ON memory_records (project_id, created_at);

CREATE TABLE code_files (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    repo_id TEXT NOT NULL,
    path TEXT NOT NULL,
    blob TEXT NOT NULL,
    language TEXT NOT NULL,
    refs_json TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (project_id, repo_id, path)
);

CREATE TABLE code_symbols (
    project_id TEXT NOT NULL,
    repo_id TEXT NOT NULL,
    path TEXT NOT NULL,
    qualified TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    line_start INTEGER NOT NULL,
    line_end INTEGER NOT NULL,
    signature TEXT NOT NULL,
    doc TEXT,
    body TEXT NOT NULL,
    rank REAL NOT NULL,
    PRIMARY KEY (project_id, repo_id, path, qualified),
    FOREIGN KEY (project_id, repo_id, path)
        REFERENCES code_files (project_id, repo_id, path) ON DELETE CASCADE
);
CREATE INDEX code_symbols_project_rank ON code_symbols (project_id, rank DESC);

CREATE TABLE module_summaries (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    text TEXT NOT NULL,
    source_hash TEXT NOT NULL,
    generated_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, path)
);

CREATE TABLE search_chunks (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    kind TEXT NOT NULL,
    source TEXT NOT NULL,
    path TEXT,
    title TEXT NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (project_id, key)
);

CREATE VIRTUAL TABLE search_chunks_fts USING fts5(
    title,
    text,
    content='search_chunks',
    content_rowid='rowid',
    tokenize='unicode61 remove_diacritics 2'
);

CREATE TRIGGER search_chunks_ai AFTER INSERT ON search_chunks BEGIN
    INSERT INTO search_chunks_fts(rowid, title, text)
    VALUES (new.rowid, new.title, new.text);
END;
CREATE TRIGGER search_chunks_ad AFTER DELETE ON search_chunks BEGIN
    INSERT INTO search_chunks_fts(search_chunks_fts, rowid, title, text)
    VALUES ('delete', old.rowid, old.title, old.text);
END;
CREATE TRIGGER search_chunks_au AFTER UPDATE ON search_chunks BEGIN
    INSERT INTO search_chunks_fts(search_chunks_fts, rowid, title, text)
    VALUES ('delete', old.rowid, old.title, old.text);
    INSERT INTO search_chunks_fts(rowid, title, text)
    VALUES (new.rowid, new.title, new.text);
END;

CREATE TABLE vector_keys (
    model TEXT NOT NULL,
    dim INTEGER NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    chunk_key TEXT NOT NULL,
    vec_rowid INTEGER NOT NULL,
    PRIMARY KEY (model, project_id, chunk_key)
);

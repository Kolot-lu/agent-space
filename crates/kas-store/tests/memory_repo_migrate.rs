//! V28 migration: old summaries get the primary repo; derived chunks are dropped.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_store::LATEST;
use rusqlite::Connection;

#[tokio::test]
async fn v28_assigns_primary_repo_and_drops_legacy_chunks() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("memory-v27.db");
    common::load_fixture_sql(&path, 27);
    let conn = Connection::open(&path).expect("open v27");
    conn.execute(
        "INSERT INTO search_chunks (project_id, key, kind, source, path, title, text)
         VALUES (
            '11111111-1111-4111-8111-111111111111',
            'sym:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa:alpha',
            'symbol',
            '{\"type\":\"symbol\",\"path\":\"src/lib.rs\",\"qualified\":\"alpha\"}',
            'src/lib.rs',
            'alpha',
            'fn alpha()'
         )",
        [],
    )
    .expect("legacy chunk");
    drop(conn);

    let _store = kas_store::open(&path).expect("migrate");
    assert_eq!(common::pragma_version(&path), LATEST);

    let conn = Connection::open(&path).expect("reopen");
    let repo_id: String = conn
        .query_row(
            "SELECT repo_id FROM module_summaries WHERE path = ''",
            [],
            |row| row.get(0),
        )
        .expect("summary repo");
    assert_eq!(repo_id, "44444444-4444-4444-8444-444444444444");

    let record_chunks: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM search_chunks WHERE key LIKE 'rec:%'",
            [],
            |row| row.get(0),
        )
        .expect("records");
    assert_eq!(record_chunks, 1);

    let legacy: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM search_chunks WHERE key LIKE 'sym:%' OR key LIKE 'sum:%'",
            [],
            |row| row.get(0),
        )
        .expect("legacy");
    assert_eq!(legacy, 0);

    let text: String = conn
        .query_row(
            "SELECT text FROM module_summaries WHERE path = '' AND repo_id = ?1",
            ["44444444-4444-4444-8444-444444444444"],
            |row| row.get(0),
        )
        .expect("summary text");
    assert_eq!(text, "Fixture overview");
}

#[tokio::test]
async fn v28_drops_orphan_symbol_vectors_and_keeps_record_vectors() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("memory-v27-vec.db");
    common::load_fixture_sql(&path, 27);
    let _ = kas_store::Store::open_in_memory().expect("vec");
    let conn = Connection::open(&path).expect("open v27");
    seed_legacy_vectors(&conn);
    drop(conn);

    let _store = kas_store::open(&path).expect("migrate");
    let _ = kas_store::Store::open_in_memory().expect("vec");
    let conn = Connection::open(&path).expect("reopen");
    let symbol_rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vec_fixture_2 WHERE chunk_key LIKE 'sym:%'",
            [],
            |row| row.get(0),
        )
        .expect("symbol vec");
    assert_eq!(symbol_rows, 0);
    let record_rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vec_fixture_2 WHERE chunk_key LIKE 'rec:%'",
            [],
            |row| row.get(0),
        )
        .expect("record vec");
    assert_eq!(record_rows, 1);
}

fn seed_legacy_vectors(conn: &Connection) {
    let project = "11111111-1111-4111-8111-111111111111";
    let symbol = "sym:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa:alpha";
    let record = "rec:88888888-8888-4888-8888-888888888888";
    conn.execute(
        "INSERT INTO search_chunks (project_id, key, kind, source, path, title, text)
         VALUES (?1, ?2, 'symbol',
                 '{\"type\":\"symbol\",\"path\":\"src/lib.rs\",\"qualified\":\"alpha\"}',
                 'src/lib.rs', 'alpha', 'fn alpha()')",
        [project, symbol],
    )
    .expect("legacy chunk");
    conn.execute_batch(
        "CREATE VIRTUAL TABLE vec_fixture_2 USING vec0(
            project_id TEXT partition key,
            embedding float[2] distance_metric=cosine,
            kind TEXT,
            +chunk_key TEXT
         )",
    )
    .expect("vec table");
    insert_vec(conn, project, "symbol", symbol, 1);
    insert_vec(conn, project, "fact", record, 2);
}

fn insert_vec(conn: &Connection, project: &str, kind: &str, key: &str, rowid: i64) {
    conn.execute(
        "INSERT INTO vec_fixture_2 (rowid, project_id, embedding, kind, chunk_key)
         VALUES (?1, ?2, '[1.0, 0.0]', ?3, ?4)",
        rusqlite::params![rowid, project, kind, key],
    )
    .expect("vec row");
    conn.execute(
        "INSERT INTO vector_keys (model, dim, project_id, chunk_key, vec_rowid)
         VALUES ('fixture', 2, ?1, ?2, ?3)",
        rusqlite::params![project, key, rowid],
    )
    .expect("vector key");
}

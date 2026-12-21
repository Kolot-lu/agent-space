//! Memory rows for schema fixtures: summaries and search chunks with repo tags from V28.

#![allow(dead_code)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_domain::ProjectId;
use rusqlite::Connection;

pub(super) fn seed_memory(conn: &Connection, project: ProjectId, version: u32) {
    let record = "88888888-8888-4888-8888-888888888888";
    conn.execute(
        "INSERT INTO memory_records
            (id, project_id, kind, status, title, body, tags, links, author, created_at,
             supersedes, superseded_by)
         VALUES (?1, ?2, 'fact', 'active', 'Fixture fact', 'Stored fixture body',
                 '[\"core\"]', '[{\"type\":\"path\",\"path\":\"crates/kas-store\"}]',
                 '{\"type\":\"user\"}', 0, NULL, NULL)",
        rusqlite::params![record, project.to_string()],
    )
    .expect("memory record");
    insert_fixture_summary(conn, project, version);
    insert_fixture_chunk(conn, project, record, version);
}

fn insert_fixture_summary(conn: &Connection, project: ProjectId, version: u32) {
    if version >= 28 {
        conn.execute(
            "INSERT INTO module_summaries
                (project_id, repo_id, path, text, source_hash, generated_at)
             VALUES (?1, '44444444-4444-4444-8444-444444444444', '', 'Fixture overview', 'tree', 0)",
            [project.to_string()],
        )
        .expect("summary");
        return;
    }
    conn.execute(
        "INSERT INTO module_summaries (project_id, path, text, source_hash, generated_at)
         VALUES (?1, '', 'Fixture overview', 'tree', 0)",
        [project.to_string()],
    )
    .expect("summary");
}

fn insert_fixture_chunk(conn: &Connection, project: ProjectId, record: &str, version: u32) {
    let key = format!("rec:{record}");
    let source = format!("{{\"type\":\"record\",\"id\":\"{record}\"}}");
    if version >= 28 {
        conn.execute(
            "INSERT INTO search_chunks (project_id, key, kind, source, path, repo_id, title, text)
             VALUES (?1, ?2, 'fact', ?3, NULL, NULL, 'Fixture fact', 'Stored fixture body')",
            rusqlite::params![project.to_string(), key, source],
        )
        .expect("chunk");
        return;
    }
    conn.execute(
        "INSERT INTO search_chunks (project_id, key, kind, source, path, title, text)
         VALUES (?1, ?2, 'fact', ?3, NULL, 'Fixture fact', 'Stored fixture body')",
        rusqlite::params![project.to_string(), key, source],
    )
    .expect("chunk");
}

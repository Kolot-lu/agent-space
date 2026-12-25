//! Chunk renames that keep vectors, and the SQL form of [`kas_app::ports::wants_vector`].

use super::names::enum_text;
use super::vectors::key_vectors;
use crate::repos::execute_unit;
use kas_app::AppResult;
use kas_app::ports::TRIVIAL_SYMBOL_MAX_CHARS;
use kas_domain::SearchKind;
use rusqlite::{OptionalExtension, params};

/// SQL condition on `search_chunks` row `alias` that matches [`kas_app::ports::wants_vector`].
pub(super) fn wants_vector_sql(alias: &str) -> AppResult<String> {
    let symbol = enum_text(SearchKind::Symbol)?;
    Ok(format!(
        "NOT ({alias}.kind = '{symbol}' \
         AND length({alias}.text) < {TRIVIAL_SYMBOL_MAX_CHARS} \
         AND length({alias}.text) - length(replace({alias}.text, char(10), '')) < 2)"
    ))
}

/// Renames chunks and their vectors; skips pairs whose source is missing or target exists.
pub(super) fn rekey(
    conn: &rusqlite::Connection,
    project: &str,
    pairs: &[(String, String)],
) -> AppResult<u64> {
    let mut moved = 0_u64;
    for (from, to) in pairs {
        if from == to || !exists(conn, project, from)? || exists(conn, project, to)? {
            continue;
        }
        execute_unit(
            conn,
            "UPDATE search_chunks SET key = ?3 WHERE project_id = ?1 AND key = ?2",
            params![project, from, to],
        )?;
        move_vectors(conn, project, from, to)?;
        moved = moved.saturating_add(1);
    }
    Ok(moved)
}

fn exists(conn: &rusqlite::Connection, project: &str, key: &str) -> AppResult<bool> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM search_chunks WHERE project_id = ?1 AND key = ?2",
            params![project, key],
            |row| row.get(0),
        )
        .optional()
        .map_err(crate::error::StoreError::from)?;
    Ok(found.is_some())
}

fn move_vectors(conn: &rusqlite::Connection, project: &str, from: &str, to: &str) -> AppResult<()> {
    for (table, rowid) in key_vectors(conn, project, from)? {
        execute_unit(
            conn,
            &format!("UPDATE {table} SET chunk_key = ?1 WHERE rowid = ?2"),
            params![to, rowid],
        )?;
    }
    execute_unit(
        conn,
        "UPDATE vector_keys SET chunk_key = ?3 WHERE project_id = ?1 AND chunk_key = ?2",
        params![project, from, to],
    )
}

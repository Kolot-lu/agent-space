//! Embeddings of a project's search chunks, one row per vector.

use super::pairs;
use crate::error::StoreError;
use crate::repos::existing_vector_table;
use rusqlite::Connection;
use serde_json::{Value, json};

/// Calls `emit` with `{model, dim, chunk_key, kind, embedding}` for every stored vector of
/// `project`. Returns the number of rows.
pub(in crate::archive) fn stream_vectors(
    conn: &Connection,
    project: &str,
    emit: &mut dyn FnMut(Value) -> Result<(), StoreError>,
) -> Result<u64, StoreError> {
    let models: Vec<(String, u32)> = pairs(
        conn,
        "SELECT DISTINCT model, dim FROM vector_keys WHERE project_id = ?1 ORDER BY model, dim",
        project,
    )?;
    let mut count = 0;
    for (model, dim) in models {
        let table = existing_vector_table(conn, &model, dim)
            .map_err(|err| StoreError::Internal(err.to_string()))?;
        let Some(table) = table else { continue };
        let mut stmt = conn.prepare(&format!(
            "SELECT chunk_key, kind, vec_to_json(embedding) FROM {table}
             WHERE project_id = ?1 ORDER BY chunk_key"
        ))?;
        let mut rows = stmt.query([project])?;
        while let Some(row) = rows.next()? {
            let embedding: String = row.get(2)?;
            emit(json!({
                "model": model,
                "dim": dim,
                "chunk_key": row.get::<_, String>(0)?,
                "kind": row.get::<_, String>(1)?,
                "embedding": serde_json::from_str::<Value>(&embedding)?,
            }))?;
            count += 1;
        }
    }
    Ok(count)
}

//! sqlite-vec tables and `vector_keys` bookkeeping.

use super::names::placeholders;
use crate::error::StoreError;
use crate::repos::{column, execute_unit, query_mapped};
use kas_app::ports::EmbedModel;
use kas_app::{AppError, AppResult};
use kas_domain::{ProjectId, SearchKind};
use rusqlite::{OptionalExtension, params, params_from_iter, types::Value};
use std::fmt::Write;

/// Drops every stored vector that belongs to `project`.
pub(crate) fn purge_project_vectors(conn: &rusqlite::Connection, project: &str) -> AppResult<()> {
    let models = project_models(conn, project)?;
    for (model, dim) in models {
        if let Some(table) = existing_table(conn, &model, dim)? {
            execute_unit(
                conn,
                &format!("DELETE FROM {table} WHERE project_id = ?1"),
                params![project],
            )?;
        }
    }
    execute_unit(
        conn,
        "DELETE FROM vector_keys WHERE project_id = ?1",
        params![project],
    )
}

/// Ensures the per-model `vec0` table exists and returns its name.
pub(crate) fn ensure_table(conn: &rusqlite::Connection, model: &EmbedModel) -> AppResult<String> {
    let table = table_name(model)?;
    if table_exists(conn, &table)? {
        return Ok(table);
    }
    let dim = model.dim;
    conn.execute_batch(&format!(
        "CREATE VIRTUAL TABLE {table} USING vec0(
            project_id TEXT partition key,
            embedding float[{dim}] distance_metric=cosine,
            kind TEXT,
            +chunk_key TEXT
         )"
    ))
    .map_err(StoreError::from)?;
    Ok(table)
}

/// Looks up an existing `vec0` table for `model`.
pub(crate) fn existing_table(
    conn: &rusqlite::Connection,
    model_id: &str,
    dim: u32,
) -> AppResult<Option<String>> {
    let table = table_name(&EmbedModel {
        id: model_id.to_owned(),
        dim,
    })?;
    if table_exists(conn, &table)? {
        Ok(Some(table))
    } else {
        Ok(None)
    }
}

/// Removes vectors (and key rows) for `keys` of `project`, all models.
pub(crate) fn drop_vectors(
    conn: &rusqlite::Connection,
    project: &str,
    keys: &[String],
) -> AppResult<()> {
    if keys.is_empty() {
        return Ok(());
    }
    for key in keys {
        for (table, rowid) in key_vectors(conn, project, key)? {
            execute_unit(
                conn,
                &format!("DELETE FROM {table} WHERE rowid = ?1"),
                params![rowid],
            )?;
        }
        execute_unit(
            conn,
            "DELETE FROM vector_keys WHERE project_id = ?1 AND chunk_key = ?2",
            params![project, key],
        )?;
    }
    Ok(())
}

/// Vector table and row of every stored vector of `key`, skipping models whose table is gone.
pub(crate) fn key_vectors(
    conn: &rusqlite::Connection,
    project: &str,
    key: &str,
) -> AppResult<Vec<(String, i64)>> {
    let rows = query_mapped(
        conn,
        "SELECT model, dim, vec_rowid FROM vector_keys
         WHERE project_id = ?1 AND chunk_key = ?2",
        params![project, key],
        |row| {
            Ok((
                column::<String>(row, 0)?,
                column::<u32>(row, 1)?,
                column::<i64>(row, 2)?,
            ))
        },
    )?;
    let mut found = Vec::with_capacity(rows.len());
    for (model, dim, rowid) in rows {
        if let Some(table) = existing_table(conn, &model, dim)? {
            found.push((table, rowid));
        }
    }
    Ok(found)
}

/// Inserts or replaces one vector for an existing chunk.
pub(crate) fn store_one(
    conn: &rusqlite::Connection,
    project: &str,
    model: &EmbedModel,
    key: &str,
    kind: &str,
    vector: &[f32],
) -> AppResult<()> {
    let table = ensure_table(conn, model)?;
    drop_vectors(conn, project, &[key.to_owned()])?;
    let json = vector_json(vector);
    conn.execute(
        &format!(
            "INSERT INTO {table} (project_id, embedding, kind, chunk_key)
             VALUES (?1, ?2, ?3, ?4)"
        ),
        params![project, json, kind, key],
    )
    .map_err(StoreError::from)?;
    let rowid = conn.last_insert_rowid();
    execute_unit(
        conn,
        "INSERT INTO vector_keys (model, dim, project_id, chunk_key, vec_rowid)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![model.id, model.dim, project, key, rowid],
    )
}

/// Nearest chunk keys in `project`, closest first.
pub(crate) fn nearest_keys(
    conn: &rusqlite::Connection,
    project: &str,
    model: &EmbedModel,
    vector: &[f32],
    kinds: &[SearchKind],
    limit: usize,
) -> AppResult<Vec<String>> {
    let Some(table) = existing_table(conn, &model.id, model.dim)? else {
        return Ok(Vec::new());
    };
    let embedded = embedded_count(conn, project, model)?;
    if embedded == 0 || limit == 0 {
        return Ok(Vec::new());
    }
    let k = i64::try_from(embedded.min(4096)).unwrap_or(4096);
    let mut sql = format!(
        "SELECT chunk_key, kind, distance FROM {table}
         WHERE embedding MATCH ? AND k = ? AND project_id = ?"
    );
    let mut values = vec![
        Value::Text(vector_json(vector)),
        Value::Integer(k),
        Value::Text(project.to_owned()),
    ];
    if !kinds.is_empty() {
        let _ = write!(sql, " AND kind IN ({})", placeholders(kinds.len()));
        for kind in kinds {
            values.push(Value::Text(super::names::enum_text(*kind)?));
        }
    }
    sql.push_str(" ORDER BY distance");
    let mut hits = query_mapped(conn, &sql, params_from_iter(values), |row| {
        Ok((column::<String>(row, 0)?, column::<f64>(row, 2)?))
    })?;
    hits.truncate(limit);
    Ok(hits.into_iter().map(|(key, _)| key).collect())
}

/// `(embedded, total)` for `model` in `project`.
pub(crate) fn coverage(
    conn: &rusqlite::Connection,
    project: ProjectId,
    model: &EmbedModel,
) -> AppResult<(u64, u64)> {
    let project = project.to_string();
    let wanted = super::search_keys::wants_vector_sql("c")?;
    let total: i64 = conn
        .query_row(
            &format!("SELECT COUNT(*) FROM search_chunks c WHERE c.project_id = ?1 AND {wanted}"),
            params![project],
            |row| row.get(0),
        )
        .map_err(StoreError::from)?;
    let embedded: i64 = conn
        .query_row(
            &format!(
                "SELECT COUNT(*) FROM vector_keys vk
                 INNER JOIN search_chunks c
                    ON c.project_id = vk.project_id AND c.key = vk.chunk_key
                 WHERE vk.project_id = ?1 AND vk.model = ?2 AND vk.dim = ?3 AND {wanted}"
            ),
            params![project, model.id, model.dim],
            |row| row.get(0),
        )
        .map_err(StoreError::from)?;
    Ok((as_u64(embedded), as_u64(total)))
}

fn embedded_count(
    conn: &rusqlite::Connection,
    project: &str,
    model: &EmbedModel,
) -> AppResult<u64> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM vector_keys
             WHERE project_id = ?1 AND model = ?2 AND dim = ?3",
            params![project, model.id, model.dim],
            |row| row.get(0),
        )
        .map_err(StoreError::from)?;
    Ok(as_u64(count))
}

fn project_models(conn: &rusqlite::Connection, project: &str) -> AppResult<Vec<(String, u32)>> {
    query_mapped(
        conn,
        "SELECT DISTINCT model, dim FROM vector_keys WHERE project_id = ?1",
        params![project],
        |row| Ok((column::<String>(row, 0)?, column::<u32>(row, 1)?)),
    )
}

fn table_name(model: &EmbedModel) -> AppResult<String> {
    if model.dim == 0 || model.dim > 4096 {
        return Err(AppError::Validation(format!(
            "embedding dimension {} is out of range",
            model.dim
        )));
    }
    let slug: String = model
        .id
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect();
    if slug.is_empty() {
        return Err(AppError::Validation("embedding model id is empty".into()));
    }
    Ok(format!("vec_{slug}_{}", model.dim))
}

fn table_exists(conn: &rusqlite::Connection, table: &str) -> AppResult<bool> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |row| row.get(0),
        )
        .optional()
        .map_err(StoreError::from)?;
    Ok(found.is_some())
}

fn vector_json(vector: &[f32]) -> String {
    let body = vector
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
    format!("[{body}]")
}

fn as_u64(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

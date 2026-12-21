//! Keyword, chunk load and vector-dimension helpers for the search index.

use super::names::{decode_source, parse_enum, placeholders};
use crate::error::StoreError;
use crate::repos::{column, query_mapped};
use kas_app::ports::EmbedModel;
use kas_app::{AppError, AppResult};
use kas_domain::{Chunk, RepoId, SearchKind};
use rusqlite::{OptionalExtension, params, params_from_iter, types::Value};
use std::fmt::Write;
use std::str::FromStr;

pub(super) fn keyword_search(
    conn: &rusqlite::Connection,
    project: &str,
    match_query: &str,
    kinds: &[String],
    limit: i64,
) -> AppResult<Vec<String>> {
    let mut sql = String::from(
        "SELECT c.key FROM search_chunks_fts
         JOIN search_chunks c ON c.rowid = search_chunks_fts.rowid
         WHERE search_chunks_fts MATCH ? AND c.project_id = ?",
    );
    let mut values = vec![
        Value::Text(match_query.to_owned()),
        Value::Text(project.to_owned()),
    ];
    if !kinds.is_empty() {
        let _ = write!(sql, " AND c.kind IN ({})", placeholders(kinds.len()));
        values.extend(kinds.iter().cloned().map(Value::Text));
    }
    sql.push_str(" ORDER BY bm25(search_chunks_fts) LIMIT ?");
    values.push(Value::Integer(limit));
    query_mapped(conn, &sql, params_from_iter(values), |row| {
        column::<String>(row, 0)
    })
}

pub(super) fn load_chunks(
    conn: &rusqlite::Connection,
    project: &str,
    keys: &[String],
) -> AppResult<Vec<Chunk>> {
    let mut out = Vec::new();
    for key in keys {
        let row = conn
            .query_row(
                "SELECT key, kind, source, path, repo_id, title, text FROM search_chunks
                 WHERE project_id = ?1 AND key = ?2",
                params![project, key],
                |row| {
                    Ok((
                        column::<String>(row, 0)?,
                        column::<String>(row, 1)?,
                        column::<String>(row, 2)?,
                        column::<Option<String>>(row, 3)?,
                        column::<Option<String>>(row, 4)?,
                        column::<String>(row, 5)?,
                        column::<String>(row, 6)?,
                    ))
                },
            )
            .optional()
            .map_err(StoreError::from)?;
        if let Some((key, kind, source, path, repo, title, text)) = row {
            out.push(Chunk {
                key,
                kind: parse_enum::<SearchKind>(&kind, "search kind")?,
                source: decode_source(&source)?,
                path,
                repo: parse_optional_repo(repo)?,
                title,
                text,
            });
        }
    }
    Ok(out)
}

fn parse_optional_repo(raw: Option<String>) -> AppResult<Option<RepoId>> {
    let Some(raw) = raw.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    RepoId::from_str(&raw)
        .map(Some)
        .map_err(|err| AppError::Storage(format!("invalid chunk repo `{raw}`: {err}")))
}

/// Turns user text into a safe FTS5 `MATCH` expression, or `None` when empty.
pub(super) fn fts_match_query(query: &str) -> Option<String> {
    let words: Vec<String> = query
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\""))
        .collect();
    if words.is_empty() {
        None
    } else {
        Some(words.join(" OR "))
    }
}

pub(super) fn check_dim<'a>(
    model: &EmbedModel,
    vectors: impl Iterator<Item = &'a [f32]>,
) -> AppResult<()> {
    for vector in vectors {
        check_vector(model, vector)?;
    }
    Ok(())
}

pub(super) fn check_vector(model: &EmbedModel, vector: &[f32]) -> AppResult<()> {
    let dim = usize::try_from(model.dim).unwrap_or(usize::MAX);
    if vector.len() == dim {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "vector length {} does not match model dimension {dim}",
            vector.len()
        )))
    }
}

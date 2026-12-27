//! Row mapping helpers for the SQLite code map.

use super::names::{enum_text, parse_enum, parse_json};
use crate::repos::{column, execute_unit, query_mapped};
use kas_app::{AppError, AppResult};
use kas_domain::{BlobHash, FileIndex, Language, RepoId, Symbol, SymbolKind};
use rusqlite::{params, params_from_iter, types::Value};
use std::str::FromStr;

pub(super) struct EncodedSymbol {
    name: String,
    qualified: String,
    kind: String,
    line_start: i64,
    line_end: i64,
    signature: String,
    doc: Option<String>,
    body: String,
    rank: f64,
}

pub(super) fn encode_symbols(symbols: &[Symbol]) -> AppResult<Vec<EncodedSymbol>> {
    symbols
        .iter()
        .map(|symbol| {
            Ok(EncodedSymbol {
                name: symbol.name.clone(),
                qualified: symbol.qualified.clone(),
                kind: enum_text(symbol.kind)?,
                line_start: i64::from(symbol.line_start),
                line_end: i64::from(symbol.line_end),
                signature: symbol.signature.clone(),
                doc: symbol.doc.clone(),
                body: symbol.body.clone(),
                rank: symbol.rank,
            })
        })
        .collect()
}

pub(super) fn insert_symbol(
    conn: &rusqlite::Connection,
    project: &str,
    repo: &str,
    path: &str,
    symbol: &EncodedSymbol,
) -> AppResult<()> {
    execute_unit(
        conn,
        "INSERT INTO code_symbols
            (project_id, repo_id, path, qualified, name, kind, line_start, line_end,
             signature, doc, body, rank)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            project,
            repo,
            path,
            symbol.qualified,
            symbol.name,
            symbol.kind,
            symbol.line_start,
            symbol.line_end,
            symbol.signature,
            symbol.doc,
            symbol.body,
            symbol.rank
        ],
    )
}

pub(super) fn load_files(conn: &rusqlite::Connection, project: &str) -> AppResult<Vec<FileIndex>> {
    let rows = query_mapped(
        conn,
        "SELECT repo_id, path, blob, language, refs_json FROM code_files
         WHERE project_id = ?1 ORDER BY path, repo_id",
        params![project],
        |row| {
            Ok((
                column::<String>(row, 0)?,
                column::<String>(row, 1)?,
                column::<String>(row, 2)?,
                column::<String>(row, 3)?,
                column::<String>(row, 4)?,
            ))
        },
    )?;
    let mut files = Vec::new();
    for (repo, path, blob, language, refs) in rows {
        let repo_id = parse_repo_id(&repo)?;
        files.push(FileIndex {
            symbols: symbols_for_file(conn, project, &repo, &path)?,
            path,
            repo: Some(repo_id),
            blob: BlobHash::new(blob)
                .map_err(|err| AppError::Storage(format!("code file blob: {err}")))?,
            language: parse_enum::<Language>(&language, "language")?,
            references: parse_json(&refs, "references")?,
        });
    }
    Ok(files)
}

fn symbols_for_file(
    conn: &rusqlite::Connection,
    project: &str,
    repo: &str,
    path: &str,
) -> AppResult<Vec<Symbol>> {
    query_mapped(
        conn,
        "SELECT repo_id, name, qualified, kind, path, line_start, line_end, signature, doc, body, rank
         FROM code_symbols
         WHERE project_id = ?1 AND repo_id = ?2 AND path = ?3
         ORDER BY line_start, qualified",
        params![project, repo, path],
        read_symbol_row,
    )?
    .into_iter()
    .map(decode_symbol)
    .collect()
}

pub(super) fn load_symbols(
    conn: &rusqlite::Connection,
    project: &str,
    repo: Option<String>,
    prefix: Option<String>,
    limit: i64,
) -> AppResult<Vec<Symbol>> {
    let mut sql = String::from(
        "SELECT repo_id, name, qualified, kind, path, line_start, line_end, signature, doc, body, rank
         FROM code_symbols WHERE project_id = ?",
    );
    let mut values = vec![Value::Text(project.to_owned())];
    if let Some(repo) = repo {
        sql.push_str(" AND repo_id = ?");
        values.push(Value::Text(repo));
    }
    if let Some(prefix) = prefix {
        sql.push_str(" AND path LIKE ? ESCAPE '\\'");
        values.push(Value::Text(format!("{}%", escape_like(&prefix))));
    }
    sql.push_str(" ORDER BY rank DESC, path ASC, line_start ASC LIMIT ?");
    values.push(Value::Integer(limit));
    query_mapped(conn, &sql, params_from_iter(values), read_symbol_row)?
        .into_iter()
        .map(decode_symbol)
        .collect()
}

/// Symbol rows without bodies, in table order.
pub(super) fn load_outline_rows(
    conn: &rusqlite::Connection,
    project: &str,
    repo: Option<String>,
) -> AppResult<Vec<SymbolRow>> {
    let mut sql = String::from(
        "SELECT repo_id, name, qualified, kind, path, line_start, line_end, signature, doc,
                '' AS body, rank
         FROM code_symbols WHERE project_id = ?",
    );
    let mut values = vec![Value::Text(project.to_owned())];
    if let Some(repo) = repo {
        sql.push_str(" AND repo_id = ?");
        values.push(Value::Text(repo));
    }
    query_mapped(conn, &sql, params_from_iter(values), read_symbol_row)
}

/// Decodes outline rows into rank, path, line order.
pub(super) fn decode_outlines(rows: Vec<SymbolRow>) -> AppResult<Vec<Symbol>> {
    let mut symbols = rows
        .into_iter()
        .map(decode_symbol)
        .collect::<AppResult<Vec<_>>>()?;
    symbols.sort_by(|left, right| {
        right
            .rank
            .total_cmp(&left.rank)
            .then_with(|| left.path.cmp(&right.path))
            .then_with(|| left.line_start.cmp(&right.line_start))
    });
    Ok(symbols)
}

/// Reads only the symbol key index, so no symbol row is loaded.
pub(super) fn load_top_folders(
    conn: &rusqlite::Connection,
    project: &str,
) -> AppResult<Vec<String>> {
    query_mapped(
        conn,
        "SELECT DISTINCT substr(path, 1, instr(path, '/') - 1) FROM code_symbols
         WHERE project_id = ?1 AND instr(path, '/') > 1
         ORDER BY 1",
        params![project],
        |row| column::<String>(row, 0),
    )
}

pub(super) struct SymbolRow {
    repo: String,
    name: String,
    qualified: String,
    kind: String,
    path: String,
    line_start: i64,
    line_end: i64,
    signature: String,
    doc: Option<String>,
    body: String,
    rank: f64,
}

fn read_symbol_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SymbolRow> {
    Ok(SymbolRow {
        repo: column(row, 0)?,
        name: column(row, 1)?,
        qualified: column(row, 2)?,
        kind: column(row, 3)?,
        path: column(row, 4)?,
        line_start: column(row, 5)?,
        line_end: column(row, 6)?,
        signature: column(row, 7)?,
        doc: column(row, 8)?,
        body: column(row, 9)?,
        rank: column(row, 10)?,
    })
}

fn decode_symbol(raw: SymbolRow) -> AppResult<Symbol> {
    Ok(Symbol {
        name: raw.name,
        qualified: raw.qualified,
        kind: parse_enum::<SymbolKind>(&raw.kind, "symbol kind")?,
        path: raw.path,
        repo: Some(parse_repo_id(&raw.repo)?),
        line_start: u32::try_from(raw.line_start)
            .map_err(|_| AppError::Storage(format!("invalid line_start {}", raw.line_start)))?,
        line_end: u32::try_from(raw.line_end)
            .map_err(|_| AppError::Storage(format!("invalid line_end {}", raw.line_end)))?,
        signature: raw.signature,
        doc: raw.doc,
        body: raw.body,
        rank: raw.rank,
    })
}

fn parse_repo_id(raw: &str) -> AppResult<RepoId> {
    RepoId::from_str(raw)
        .map_err(|err| AppError::Storage(format!("invalid repo id `{raw}`: {err}")))
}

fn escape_like(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

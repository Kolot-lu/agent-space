//! Row mapping helpers for the SQLite code map.

use super::names::{enum_text, parse_enum, parse_json};
use crate::repos::{column, execute_unit, query_mapped};
use kas_app::{AppError, AppResult};
use kas_domain::{BlobHash, FileIndex, Language, Symbol, SymbolKind};
use rusqlite::{params, params_from_iter, types::Value};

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
        files.push(FileIndex {
            symbols: symbols_for_file(conn, project, &repo, &path)?,
            path,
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
        "SELECT name, qualified, kind, path, line_start, line_end, signature, doc, body, rank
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
    prefix: Option<String>,
    limit: i64,
) -> AppResult<Vec<Symbol>> {
    let mut sql = String::from(
        "SELECT name, qualified, kind, path, line_start, line_end, signature, doc, body, rank
         FROM code_symbols WHERE project_id = ?",
    );
    let mut values = vec![Value::Text(project.to_owned())];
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

type SymbolRow = (
    String,
    String,
    String,
    String,
    i64,
    i64,
    String,
    Option<String>,
    String,
    f64,
);

fn read_symbol_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SymbolRow> {
    Ok((
        column(row, 0)?,
        column(row, 1)?,
        column(row, 2)?,
        column(row, 3)?,
        column(row, 4)?,
        column(row, 5)?,
        column(row, 6)?,
        column(row, 7)?,
        column(row, 8)?,
        column(row, 9)?,
    ))
}

fn decode_symbol(raw: SymbolRow) -> AppResult<Symbol> {
    let (name, qualified, kind, path, line_start, line_end, signature, doc, body, rank) = raw;
    Ok(Symbol {
        name,
        qualified,
        kind: parse_enum::<SymbolKind>(&kind, "symbol kind")?,
        path,
        line_start: u32::try_from(line_start)
            .map_err(|_| AppError::Storage(format!("invalid line_start {line_start}")))?,
        line_end: u32::try_from(line_end)
            .map_err(|_| AppError::Storage(format!("invalid line_end {line_end}")))?,
        signature,
        doc,
        body,
        rank,
    })
}

fn escape_like(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

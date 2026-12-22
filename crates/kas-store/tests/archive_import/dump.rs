//! Normalized table dumps of a project, to compare databases before and after an import.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::harness::db_path;
use crate::support::Seeded;
use kas_app::ArchiveOptions;
use rusqlite::Connection;
use serde_json::Value;
use std::collections::BTreeMap;

const TABLES: &[(&str, &str, &str)] = &[
    (
        "projects",
        "id, name, created_at_nanos, description, icon_kind, isolation, forge_json",
        "id = ?1",
    ),
    ("settings_project", "*", "project_id = ?1"),
    ("settings_role", "*", "project_id = ?1"),
    ("project_autonomy", "*", "project_id = ?1"),
    ("tasks", "*", "project_id = ?1"),
    ("reports", "*", "project_id = ?1"),
    ("task_reviews", "*", "project_id = ?1"),
    ("plan_nodes", "*", "project_id = ?1"),
    ("plan_edges", "*", "project_id = ?1"),
    ("plan_phases", "*", "project_id = ?1"),
    ("memory_records", "*", "project_id = ?1"),
    (
        "rule_meta",
        "*",
        "record_id IN (SELECT id FROM memory_records WHERE project_id = ?1)",
    ),
    ("skills", "*", "project_id = ?1"),
    ("secrets", "*", "project_id = ?1"),
    ("attachments", "*", "project_id = ?1"),
    ("agents", "id, project_id, name", "project_id = ?1"),
    (
        "agent_events",
        "*",
        "agent_id IN (SELECT id FROM agents WHERE project_id = ?1)",
    ),
    ("messages", "*", "project_id = ?1"),
    ("feed_entries", "*", "project_id = ?1"),
    ("questions", "*", "project_id = ?1"),
    ("usage_entries", "*", "project_id = ?1"),
    ("changesets", "*", "project_id = ?1"),
    ("code_files", "*", "project_id = ?1"),
    ("code_symbols", "*", "project_id = ?1"),
    ("search_chunks", "*", "project_id = ?1"),
];

/// Every table of the project, rows as normalized text (JSON columns compared as JSON).
pub(crate) fn dump(seeded: &Seeded, project: &str) -> BTreeMap<String, Vec<Vec<String>>> {
    let conn = Connection::open(db_path(seeded)).expect("db");
    let mut out = BTreeMap::new();
    for (table, columns, filter) in TABLES {
        let mut stmt = conn
            .prepare(&format!("SELECT {columns} FROM {table} WHERE {filter}"))
            .expect(table);
        let width = stmt.column_count();
        let mut rows: Vec<Vec<String>> = stmt
            .query_map([project], |row| {
                (0..width).map(|i| row.get_ref(i).map(cell)).collect()
            })
            .expect(table)
            .map(|row| row.expect("row"))
            .collect();
        rows.sort();
        out.insert((*table).to_owned(), rows);
    }
    out
}

fn cell(value: rusqlite::types::ValueRef<'_>) -> String {
    use rusqlite::types::ValueRef;
    match value {
        ValueRef::Null => "NULL".to_owned(),
        ValueRef::Integer(n) => n.to_string(),
        ValueRef::Real(n) => n.to_string(),
        ValueRef::Text(bytes) => {
            let text = String::from_utf8_lossy(bytes).into_owned();
            match serde_json::from_str::<Value>(&text) {
                Ok(json @ (Value::Object(_) | Value::Array(_))) => json.to_string(),
                _ => text,
            }
        }
        ValueRef::Blob(bytes) => format!("blob:{}", bytes.len()),
    }
}

/// UUID-shaped substrings of every cell of a dump.
pub(crate) fn uuids_in(
    dump: &BTreeMap<String, Vec<Vec<String>>>,
) -> std::collections::BTreeSet<String> {
    let mut found = std::collections::BTreeSet::new();
    for cell in dump.values().flatten().flatten() {
        let bytes = cell.as_bytes();
        for start in 0..bytes.len().saturating_sub(35) {
            let window = &bytes[start..start + 36];
            let shaped = window.iter().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    *b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            });
            if shaped {
                found.insert(cell[start..start + 36].to_owned());
            }
        }
    }
    found
}

/// Only the tables the options export (the rest is not in the archive).
pub(crate) fn trim(
    mut dump: BTreeMap<String, Vec<Vec<String>>>,
    options: ArchiveOptions,
) -> BTreeMap<String, Vec<Vec<String>>> {
    let history = [
        "agents",
        "agent_events",
        "messages",
        "feed_entries",
        "questions",
    ];
    let more = ["usage_entries", "changesets"];
    let index = ["code_files", "code_symbols", "search_chunks"];
    let drop: Vec<&str> = [
        (!options.include_history, history.iter().chain(more.iter())),
        (!options.include_index, index.iter().chain([].iter())),
    ]
    .into_iter()
    .filter(|(off, _)| *off)
    .flat_map(|(_, tables)| tables.copied())
    .collect();
    for table in drop {
        dump.remove(table);
    }
    dump
}

pub(crate) fn raw(seeded: &Seeded, sql: &str, params: &[&dyn rusqlite::ToSql]) {
    Connection::open(db_path(seeded))
        .expect("db")
        .execute(sql, params)
        .expect(sql);
}

pub(crate) fn scalar(seeded: &Seeded, sql: &str, params: &[&dyn rusqlite::ToSql]) -> String {
    Connection::open(db_path(seeded))
        .expect("db")
        .query_row(sql, params, |row| {
            Ok(match row.get::<_, rusqlite::types::Value>(0)? {
                rusqlite::types::Value::Text(text) => text,
                other => format!("{other:?}")
                    .replace("Integer(", "")
                    .replace(')', ""),
            })
        })
        .expect(sql)
}

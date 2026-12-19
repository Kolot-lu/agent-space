//! Load, build, dump and normalize schema fixtures for migration tests.

#![allow(dead_code)]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::format_collect,
    clippy::format_push_string,
    clippy::manual_string_new
)]

use super::fixture_seed::fixture_root;
use kas_store::version_sql;
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Path of the checked-in SQL fixture for schema version `n`.
pub(crate) fn fixture_path(n: u32) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/schema")
        .join(format!("v{n}.sql"))
}

/// Placeholder for the seeded root in a plain SQL text column.
const ROOT_TOKEN: &str = "__FIXTURE_ROOT__";
/// Placeholder for the seeded root inside a JSON string value.
const ROOT_JSON_TOKEN: &str = "__FIXTURE_ROOT_JSON__";

/// JSON string body (no surrounding quotes) for `root`.
fn json_body(root: &Path) -> String {
    let quoted = serde_json::to_string(&root.to_string_lossy()).expect("json path");
    quoted[1..quoted.len() - 1].to_owned()
}

/// Fills the root placeholders with an absolute path valid on this OS.
fn fill_root_tokens(sql: &str, root: &Path) -> String {
    sql.replace(ROOT_JSON_TOKEN, &json_body(root))
        .replace(ROOT_TOKEN, &root.to_string_lossy())
}

/// Replaces the seeded root with placeholders so fixtures hold no machine paths.
fn tokenize_root(sql: &str, root: &Path) -> String {
    let json = format!("\"{}\"", json_body(root));
    let plain = format!("'{}'", root.to_string_lossy());
    sql.replace(&json, &format!("\"{ROOT_JSON_TOKEN}\""))
        .replace(&plain, &format!("'{ROOT_TOKEN}'"))
}

/// Applies the v`n` fixture SQL and sets `user_version` to `n`.
pub(crate) fn load_fixture_sql(path: &Path, n: u32) {
    let raw = std::fs::read_to_string(fixture_path(n)).expect("read fixture");
    let root = path
        .parent()
        .expect("fixture db has a parent dir")
        .join("fixture-project");
    let sql = fill_root_tokens(&raw, &root);
    register_sqlite_vec();
    let conn = Connection::open(path).expect("create");
    conn.pragma_update(None, "foreign_keys", false)
        .expect("fk off");
    conn.execute_batch(&sql).expect("apply fixture");
    rebuild_fts_if_present(&conn);
    conn.pragma_update(None, "user_version", n)
        .expect("user_version");
}

fn rebuild_fts_if_present(conn: &Connection) {
    let present: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'search_chunks_fts'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    if present > 0 {
        conn.execute_batch("INSERT INTO search_chunks_fts(search_chunks_fts) VALUES('rebuild');")
            .expect("rebuild fts");
    }
}

fn register_sqlite_vec() {
    kas_store::Store::open_in_memory().expect("register sqlite-vec");
}

/// Builds a DB by applying migrations V1..=`target` only.
pub(crate) fn build_versioned_db(path: &Path, target: u32) {
    register_sqlite_vec();
    let mut conn = Connection::open(path).expect("create");
    for (idx, (_name, sql)) in version_sql().iter().enumerate() {
        let version = u32::try_from(idx + 1).expect("version");
        if version > target {
            break;
        }
        let tx = conn.transaction().expect("tx");
        tx.execute_batch(sql).expect("sql");
        tx.pragma_update(None, "user_version", version)
            .expect("version");
        tx.commit().expect("commit");
    }
}

/// Row counts for every user table, keyed by table name.
pub(crate) fn table_counts(path: &Path) -> BTreeMap<String, i64> {
    register_sqlite_vec();
    let conn = Connection::open(path).expect("open");
    let names = user_tables(&conn);
    let mut out = BTreeMap::new();
    for name in names {
        let count: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM \"{name}\""), [], |row| {
                row.get(0)
            })
            .expect("count");
        out.insert(name, count);
    }
    out
}

/// Stable `sqlite_master` dump for schema comparison.
pub(crate) fn normalized_master(path: &Path) -> String {
    register_sqlite_vec();
    let conn = Connection::open(path).expect("open");
    let mut stmt = conn
        .prepare(
            "SELECT type, name, tbl_name, sql FROM sqlite_master
             WHERE name NOT LIKE 'sqlite_%'
             ORDER BY type, name",
        )
        .expect("prepare");
    // Shadow tables of FTS5 / vec0 are compared through their virtual table SQL.
    let rows: Vec<String> = stmt
        .query_map([], |row| {
            Ok(format!(
                "{}|{}|{}|{}",
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?.unwrap_or_default()
            ))
        })
        .expect("map")
        .map(|r| r.expect("row"))
        .collect();
    rows.join("\n")
}

/// `normalized_master` of a freshly opened latest-schema DB.
pub(crate) fn normalized_master_of_fresh_db() -> String {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("fresh.db");
    let _ = kas_store::open(&path).expect("fresh");
    normalized_master(&path)
}

/// SQL dump of schema + data for writing fixture files.
pub(crate) fn dump_sql(path: &Path) -> String {
    register_sqlite_vec();
    let conn = Connection::open(path).expect("open");
    let mut out =
        String::from("-- Generated schema fixture. Do not edit by hand unless reviewing.\n");
    let shadows = shadow_tables(&conn);
    let virtuals = virtual_tables(&conn);
    let mut stmt = conn
        .prepare(
            "SELECT type, name, sql FROM sqlite_master
             WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%'
             ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 ELSE 2 END, name",
        )
        .expect("prepare");
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>("type")?,
                row.get::<_, String>("name")?,
                row.get::<_, String>("sql")?,
            ))
        })
        .expect("query");
    let mut tables = Vec::new();
    for row in rows {
        let (kind, name, sql) = row.expect("row");
        if shadows.contains(&name) {
            continue;
        }
        out.push_str(&sql);
        out.push_str(";\n");
        if kind == "table" && !virtuals.contains(&name) {
            tables.push(name);
        }
    }
    tables.sort_by(|left, right| {
        let left_rank = i32::from(left != "projects");
        let right_rank = i32::from(right != "projects");
        left_rank.cmp(&right_rank).then_with(|| left.cmp(right))
    });
    for table in tables {
        append_table_inserts(&conn, &mut out, &table);
    }
    tokenize_root(&out, &fixture_root())
}

fn user_tables(conn: &Connection) -> Vec<String> {
    let shadows = shadow_tables(conn);
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .expect("tables");
    stmt.query_map([], |row| row.get(0))
        .expect("map")
        .map(|row| row.expect("name"))
        .filter(|name: &String| !shadows.contains(name))
        .collect()
}

fn virtual_tables(conn: &Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE sql LIKE 'CREATE VIRTUAL TABLE%'")
        .expect("virtual");
    stmt.query_map([], |row| row.get(0))
        .expect("map")
        .map(|row| row.expect("name"))
        .collect()
}

fn shadow_tables(conn: &Connection) -> Vec<String> {
    let virtuals = virtual_tables(conn);
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")
        .expect("tables");
    stmt.query_map([], |row| row.get::<_, String>(0))
        .expect("map")
        .map(|row| row.expect("name"))
        .filter(|name| {
            virtuals
                .iter()
                .any(|virtual_name| name.starts_with(&format!("{virtual_name}_")))
        })
        .collect()
}

fn append_table_inserts(conn: &Connection, out: &mut String, table: &str) {
    let mut q = conn
        .prepare(&format!("SELECT * FROM \"{table}\""))
        .expect("select");
    let col_count = q.column_count();
    let col_names: Vec<String> = (0..col_count)
        .map(|i| q.column_name(i).expect("col").to_owned())
        .collect();
    let rows = q
        .query_map([], |row| {
            let mut vals = Vec::new();
            for i in 0..col_count {
                vals.push(sql_literal(row, i)?);
            }
            Ok(vals)
        })
        .expect("map");
    for row in rows {
        let vals = row.expect("vals");
        out.push_str(&format!(
            "INSERT INTO \"{table}\" ({}) VALUES ({});\n",
            col_names
                .iter()
                .map(|c| format!("\"{c}\""))
                .collect::<Vec<_>>()
                .join(", "),
            vals.join(", ")
        ));
    }
}

fn sql_literal(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<String> {
    match row.get_ref(idx)? {
        rusqlite::types::ValueRef::Null => Ok("NULL".into()),
        rusqlite::types::ValueRef::Integer(v) => Ok(v.to_string()),
        rusqlite::types::ValueRef::Real(v) => Ok(v.to_string()),
        rusqlite::types::ValueRef::Text(v) => {
            let s = std::str::from_utf8(v).unwrap_or("");
            Ok(format!("'{}'", s.replace('\'', "''")))
        }
        rusqlite::types::ValueRef::Blob(v) => {
            let hex: String = v.iter().map(|b| format!("{b:02X}")).collect();
            Ok(format!("X'{hex}'"))
        }
    }
}

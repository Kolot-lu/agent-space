//! Drop sqlite-vec rows whose chunk key is no longer indexed.

use crate::error::StoreError;
use rusqlite::Connection;

/// Schema version that re-keyed symbol and summary chunks by repo.
pub(crate) const REPO_KEYS_VERSION: u32 = 28;

/// Removes `vec0` rows whose `chunk_key` is missing from `vector_keys` or `search_chunks`.
///
/// Runs after migrations so V28 can delete derived `sym:` / `sum:` keys in SQL while
/// the per-model vector tables are cleaned here.
pub(crate) fn drop_orphan_vec_rows(conn: &Connection) -> Result<(), StoreError> {
    for table in vec0_tables(conn)? {
        conn.execute(
            &format!(
                "DELETE FROM {table}
                 WHERE chunk_key NOT IN (SELECT chunk_key FROM vector_keys)
                    OR chunk_key NOT IN (SELECT key FROM search_chunks)"
            ),
            [],
        )?;
    }
    Ok(())
}

fn vec0_tables(conn: &Connection) -> Result<Vec<String>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master
         WHERE sql LIKE '%USING vec0%'
         ORDER BY name",
    )?;
    let names = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut tables = Vec::new();
    for name in names {
        let name = name?;
        if safe_vec_table(&name) {
            tables.push(name);
        }
    }
    Ok(tables)
}

fn safe_vec_table(name: &str) -> bool {
    name.starts_with("vec_")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

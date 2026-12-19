//! sqlite-vec auto-extension registration.
//!
//! `sqlite3_auto_extension` is process-global and must run once before any
//! [`rusqlite::Connection`] that will load `vec0` tables is opened.

use std::sync::Once;

static REGISTER: Once = Once::new();

/// Registers the sqlite-vec SQLite extension for this process.
///
/// Safe to call repeatedly; the C entrypoint is installed on the first call.
pub(crate) fn register() {
    REGISTER.call_once(register_once);
}

#[allow(unsafe_code, clippy::missing_transmute_annotations)]
fn register_once() {
    // SAFETY: `sqlite3_vec_init` is sqlite-vec's documented C extension entrypoint.
    // SQLite's `sqlite3_auto_extension` stores that function pointer and invokes it
    // for every subsequent connection. We register exactly once, before opening
    // connections, which is the official sqlite-vec + rusqlite pattern.
    unsafe {
        rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
            sqlite_vec::sqlite3_vec_init as *const (),
        )));
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::register;
    use rusqlite::Connection;

    #[test]
    fn sqlite_vec_registers_and_runs_knn() {
        register();
        let conn = Connection::open_in_memory().expect("open");
        let version: String = conn
            .query_row("SELECT vec_version()", [], |row| row.get(0))
            .expect("vec_version");
        assert!(version.starts_with('v'), "unexpected vec_version {version}");

        conn.execute_batch(
            "CREATE VIRTUAL TABLE vec_smoke USING vec0(
                embedding float[2] distance_metric=cosine
             );
             INSERT INTO vec_smoke(rowid, embedding) VALUES (1, '[1.0, 0.0]');
             INSERT INTO vec_smoke(rowid, embedding) VALUES (2, '[0.0, 1.0]');",
        )
        .expect("vec0 table");

        let nearest: i64 = conn
            .query_row(
                "SELECT rowid FROM vec_smoke
                 WHERE embedding MATCH '[1.0, 0.0]' AND k = 1
                 ORDER BY distance",
                [],
                |row| row.get(0),
            )
            .expect("knn");
        assert_eq!(nearest, 1);
    }
}

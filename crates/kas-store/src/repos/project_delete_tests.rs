//! Project removal covers every table of the schema that has a `project_id` column.

use super::removed_tables;
use crate::db::Db;

fn tables_with_project_id() -> Vec<String> {
    let db = Db::open_memory().expect("db");
    let conn = db.lock().expect("lock");
    let mut stmt = conn
        .prepare(
            "SELECT m.name FROM sqlite_master m
             WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite_%'
               AND EXISTS (SELECT 1 FROM pragma_table_info(m.name) c WHERE c.name = 'project_id')
             ORDER BY m.name",
        )
        .expect("prepare");
    stmt.query_map([], |row| row.get::<_, String>(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

#[test]
fn every_table_with_a_project_id_column_is_cleared_on_removal() {
    let listed = removed_tables();
    let missing: Vec<String> = tables_with_project_id()
        .into_iter()
        .filter(|table| !listed.contains(&table.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "add these tables to the project removal list: {missing:?}"
    );
}

#[test]
fn the_removal_list_names_only_tables_that_exist() {
    let schema = tables_with_project_id();
    for table in removed_tables() {
        assert!(
            schema.iter().any(|name| name == table),
            "{table} has no project_id column"
        );
    }
}

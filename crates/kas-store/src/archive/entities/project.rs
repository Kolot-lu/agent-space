//! `project.json`: settings of one project, without local-only paths and tokens.

use super::rows::row_json;
use crate::error::StoreError;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value, json};

/// Builds the single `project.json` value, or `None` when the project is missing.
pub(in crate::archive) fn project_row(
    conn: &Connection,
    project: &str,
) -> Result<Option<Value>, StoreError> {
    let base = conn
        .query_row(
            "SELECT id, name, created_at_nanos, repos_json, description, icon_kind,
                    icon_value, icon_color, isolation, coordinator_can_edit_identity, forge_json
             FROM projects WHERE id = ?1",
            [project],
            |row| {
                Ok(json!({
                    "id": row.get::<_, String>(0)?,
                    "name": row.get::<_, String>(1)?,
                    "created_at_nanos": row.get::<_, i64>(2)?,
                    "repos": repos(&row.get::<_, String>(3)?),
                    "description": row.get::<_, Option<String>>(4)?,
                    "icon": {
                        "kind": row.get::<_, String>(5)?,
                        "value": row.get::<_, Option<String>>(6)?,
                        "color": row.get::<_, Option<String>>(7)?,
                    },
                    "isolation": row.get::<_, String>(8)?,
                    "coordinator_can_edit_identity": row.get::<_, i64>(9)? != 0,
                    "forge": forge(row.get::<_, Option<String>>(10)?.as_deref()),
                }))
            },
        )
        .optional()?;
    let Some(Value::Object(mut object)) = base else {
        return Ok(None);
    };
    object.insert("autonomy".to_owned(), autonomy(conn, project)?);
    object.insert(
        "settings_project".to_owned(),
        one_row(
            conn,
            "SELECT coordinator_provider, coordinator_model, coordinator_reasoning_effort,
                    worker_provider, worker_model, worker_reasoning_effort
             FROM settings_project WHERE project_id = ?1",
            project,
        )?,
    );
    object.insert(
        "settings_role".to_owned(),
        Value::Array(many_rows(
            conn,
            "SELECT role, provider, model, reasoning_effort FROM settings_role
             WHERE project_id = ?1 ORDER BY role",
            project,
        )?),
    );
    Ok(Some(Value::Object(object)))
}

/// Forge settings as stored: the token is only a reference to a project secret, never a value.
fn forge(text: Option<&str>) -> Value {
    text.and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or(Value::Null)
}

/// Repos as id + name + remote + default branch + informative path + primary + roles + checks.
fn repos(repos_json: &str) -> Value {
    let list: Vec<Value> = serde_json::from_str(repos_json).unwrap_or_default();
    Value::Array(
        list.into_iter()
            .map(|repo| {
                json!({
                    "id": repo.get("id"),
                    "name": repo.get("name"),
                    "remote": repo.get("remote"),
                    "default_branch": repo.get("default_branch"),
                    "original_path": repo.get("path"),
                    "primary": repo.get("primary").cloned().unwrap_or(Value::Bool(false)),
                    "roles": repo.get("roles").cloned().unwrap_or_else(|| json!([])),
                    "merge_checks": repo.get("merge_checks").cloned().unwrap_or_else(|| json!([])),
                })
            })
            .collect(),
    )
}

fn autonomy(conn: &Connection, project: &str) -> Result<Value, StoreError> {
    let payload: Option<String> = conn
        .query_row(
            "SELECT payload FROM project_autonomy WHERE project_id = ?1",
            [project],
            |row| row.get(0),
        )
        .optional()?;
    Ok(match payload {
        Some(text) => serde_json::from_str(&text)?,
        None => Value::Null,
    })
}

fn one_row(conn: &Connection, sql: &str, project: &str) -> Result<Value, StoreError> {
    Ok(many_rows(conn, sql, project)?
        .into_iter()
        .next()
        .unwrap_or(Value::Null))
}

fn many_rows(conn: &Connection, sql: &str, project: &str) -> Result<Vec<Value>, StoreError> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<String> = stmt.column_names().map(str::to_owned).collect();
    let mut rows = stmt.query([project])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut object = Map::new();
        for (index, name) in names.iter().enumerate() {
            object.insert(name.clone(), row_json(row.get_ref(index)?)?);
        }
        out.push(Value::Object(object));
    }
    Ok(out)
}

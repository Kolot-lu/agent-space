//! `{"$secret": NAME}` placeholders on import: resolved to the target project's secrets by name.

use super::super::reader::collect_secrets;
use super::{Job, st};
use kas_app::AppResult;
use rusqlite::types::Value as Sql;
use rusqlite::{OptionalExtension, Transaction, params_from_iter};
use serde_json::{Value, json};
use std::collections::BTreeSet;

impl Job<'_> {
    /// Resolves the placeholders of an MCP server row; other files only note missing names.
    pub(super) fn resolve_placeholders(
        &mut self,
        tx: &Transaction<'_>,
        file: &str,
        data: &mut Value,
    ) -> AppResult<()> {
        if file == "mcp_servers.jsonl" {
            for list in ["env", "headers"] {
                let Some(Value::Array(bindings)) = data.pointer_mut(&format!("/transport/{list}"))
                else {
                    continue;
                };
                for binding in bindings {
                    self.resolve_binding(tx, binding)?;
                }
            }
        }
        let mut names = BTreeSet::new();
        collect_secrets(data, &mut names);
        for name in names {
            if self.secret_id(tx, &name)?.is_none() {
                self.missing.insert(name);
            }
        }
        Ok(())
    }

    /// A placeholder becomes a reference to the secret of that name; without one the
    /// binding is left empty (never an invented value) and the name is reported.
    fn resolve_binding(&mut self, tx: &Transaction<'_>, binding: &mut Value) -> AppResult<()> {
        let Some(name) = binding
            .pointer("/value/$secret")
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return Ok(());
        };
        binding["value"] = if let Some(id) = self.secret_id(tx, &name)? {
            json!({ "type": "secret", "id": id })
        } else {
            self.missing.insert(name);
            json!({ "type": "plain", "value": "" })
        };
        Ok(())
    }

    fn secret_id(&self, tx: &Transaction<'_>, name: &str) -> AppResult<Option<String>> {
        tx.query_row(
            "SELECT id FROM secrets WHERE project_id = ?1 AND name = ?2
             ORDER BY scope_kind = 'project' DESC, env LIMIT 1",
            [&self.target, name],
            |row| row.get(0),
        )
        .optional()
        .map_err(st)
    }
}

const SECRET_COLUMNS: &str = "id, project_id, scope_kind, scope_repo, env, name, payload";

pub(super) fn read_secrets(tx: &Transaction<'_>, project: &str) -> AppResult<Vec<Vec<Sql>>> {
    let mut stmt = tx
        .prepare(&format!(
            "SELECT {SECRET_COLUMNS} FROM secrets WHERE project_id = ?1"
        ))
        .map_err(st)?;
    let rows = stmt
        .query_map([project], |row| {
            (0..7).map(|i| row.get::<_, Sql>(i)).collect()
        })
        .map_err(st)?;
    rows.collect::<Result<_, _>>().map_err(st)
}

pub(super) fn restore_secrets(tx: &Transaction<'_>, rows: &[Vec<Sql>]) -> AppResult<()> {
    for row in rows {
        tx.execute(
            &format!(
                "INSERT OR REPLACE INTO secrets ({SECRET_COLUMNS})
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
            ),
            params_from_iter(row.iter()),
        )
        .map_err(st)?;
    }
    Ok(())
}
